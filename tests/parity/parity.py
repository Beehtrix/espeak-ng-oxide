"""Compares two builds of the Rust port against C espeak-ng and reports what the newer one breaks.

See README.md. Exit status: 0 clean, 1 findings, 2 setup failure.
"""
import argparse
import hashlib
import json
import os
import shlex
import shutil
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
from collections import Counter, namedtuple
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from pathlib import Path
from typing import Optional

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import rows  # noqa: E402

C_COMMIT = "f0fb11a8"
C_LIBS = ("src/libespeak-ng/libespeak-ng.a", "src/speechPlayer/libspeechPlayer.a", "src/ucd-tools/libucd.a")
C_FLAGS = ("-DCMAKE_BUILD_TYPE=Release", "-DUSE_MBROLA=OFF", "-DUSE_LIBSONIC=OFF", "-DUSE_LIBPCAUDIO=OFF",
           "-DUSE_ASYNC=OFF", "-DBUILD_SHARED_LIBS=OFF")
CLI_MODES = ("x", "ipa", "w")
ENGINES = ("C", "base", "new")
SIZES = (40_000, 160_000)
TEST_OPTIONS = ["--release", "--locked", "--no-fail-fast"]
CAPI = "espeak-ng-oxide-capi"
GATES = (
    ("clippy", ["cargo", "clippy", "--locked", "--workspace", "--all-targets", "--", "-D", "warnings"]),
    ("golden", [sys.executable, "-I", "tests/golden/check.py"]),
    ("ratchet-selftest", [sys.executable, "-I", "tests/golden/test_ratchet.py"]),
    ("wav-events-selftest", [sys.executable, "-I", "tests/golden/test_wav_events.py"]),
    ("tools-selftest", [sys.executable, "-I", "tests/golden/test_tools.py"]),
    ("parity-selftest", [sys.executable, "-I", "tests/parity/test_parity.py"]),
    ("wav-events", [sys.executable, "-I", "tests/golden/wav_events.py"]),
)

Engine = namedtuple("Engine", "cli probe data env source outputs", defaults=(None,))


class SetupError(Exception):
    pass


@dataclass(frozen=True)
class Settings:
    espeak_repo: Optional[str]

    @classmethod
    def from_env(cls):
        return cls(espeak_repo=os.environ.get("ESPEAK_C_REPO"))


def sh(command, **options):
    done = subprocess.run([str(part) for part in command], capture_output=True, **options)
    if done.returncode:
        tail = done.stderr.decode("utf-8", "replace")[-3000:]
        raise SetupError(f"{shlex.join(map(str, command))} failed:\n{tail}")
    return done.stdout


# --- C reference ----------------------------------------------------------

def blob_id(data):
    return hashlib.sha1(b"blob %d\0" % len(data) + data, usedforsecurity=False).hexdigest()


def verify_c_source(repo, source):
    if not repo:
        raise SetupError("pass --espeak-repo (or set ESPEAK_C_REPO) to a clone of C espeak-ng")
    listing = sh(["git", "-C", repo, "ls-tree", "-r", C_COMMIT, "--", "src"]).decode()
    wrong = []
    for line in listing.splitlines():
        meta, path = line.split("\t", 1)
        mode, _, wanted = meta.split()
        file = source / path
        if mode != "120000" and not (file.is_file() and blob_id(file.read_bytes()) == wanted):
            wrong.append(path)
    if wrong:
        raise SetupError(f"{source} differs from {C_COMMIT} in {len(wrong)} files, first: {wrong[:5]}")


def import_c(repo, build, source, home):
    verify_c_source(repo, source)
    staging = home.with_name(home.name + ".partial")
    shutil.rmtree(staging, ignore_errors=True)
    (staging / "lib").mkdir(parents=True)
    shutil.copy2(build / "src/espeak-ng", staging / "espeak-ng")
    for library in C_LIBS:
        shutil.copy2(build / library, staging / "lib")
    shutil.copytree(source / "src/include", staging / "include")
    shutil.copytree(build / "espeak-ng-data", staging / "espeak-ng-data")
    staging.rename(home)


def build_c(repo, home):
    if not shutil.which("cmake"):
        raise SetupError("cmake is not installed: install it, or pass --c-build and --c-src once")
    if not repo:
        raise SetupError("pass --espeak-repo (or set ESPEAK_C_REPO) to a clone of C espeak-ng")
    work = home.parent / "c-work"
    extract(repo, C_COMMIT, work / "src")
    sh(["cmake", "-S", work / "src", "-B", work / "build", *C_FLAGS])
    sh(["cmake", "--build", work / "build", "--parallel", str(os.cpu_count())])
    import_c(repo, work / "build", work / "src", home)


def compile_probe(include, output, libraries):
    with tempfile.TemporaryDirectory(dir=output.parent) as staging:
        built = Path(staging) / output.name
        sh(["gcc", "-O1", "-I", include, "-o", built, HERE / "probe.c", *libraries])
        built.replace(output)


def c_engine(options):
    home = options.cache / "c" / C_COMMIT
    if not home.exists():
        home.parent.mkdir(parents=True, exist_ok=True)
        if options.c_build and not options.c_src:
            raise SetupError("--c-build needs --c-src")
        if options.c_build:
            import_c(options.espeak_repo, options.c_build, options.c_src, home)
        else:
            build_c(options.espeak_repo, home)
    libraries = [home / "lib" / Path(name).name for name in C_LIBS]
    compile_probe(home / "include", home / "probe", [*libraries, "-lstdc++", "-lm", "-lpthread"])
    return Engine(home / "espeak-ng", home / "probe", home, {}, home)


# --- Rust builds ----------------------------------------------------------

def extract(repo, commit, destination):
    if (destination / ".extracted").exists():
        return
    shutil.rmtree(destination, ignore_errors=True)
    destination.mkdir(parents=True)
    with tempfile.TemporaryFile() as archive:
        archive.write(sh(["git", "-C", repo, "archive", commit]))
        archive.seek(0)
        with tarfile.open(fileobj=archive) as tar:
            tar.extractall(destination, filter="data")
    (destination / ".extracted").touch()


def rust_source(spec, options):
    if Path(spec).is_dir():
        return Path(spec).resolve()
    commit = sh(["git", "-C", options.repo, "rev-parse", "--verify", f"{spec}^{{commit}}"]).decode().strip()
    destination = options.cache / "rs" / commit
    extract(options.repo, commit, destination)
    return destination


def package_args(source):
    manifest = (source / "Cargo.toml").read_text()
    prefix = "espeak-ng-oxide" if 'name        = "espeak-ng-oxide"' in manifest else "espeak-ng"
    return ["-p", prefix, "-p", f"{prefix}-capi"]


def link_library(shared, library):
    with tempfile.TemporaryDirectory(dir=shared.parent) as staging:
        link = Path(staging) / shared.name
        link.symlink_to(library)
        link.replace(shared)


def rust_engine(spec, c_home, options):
    source = rust_source(spec, options)
    target = source / "target"
    print(f"building {spec} in {source}", flush=True)
    sh(["cargo", "build", "--release", "--locked", *package_args(source)],
       cwd=source, env={**os.environ, "CARGO_TARGET_DIR": str(target)})
    libraries = target / "parity-lib"
    libraries.mkdir(exist_ok=True)
    shared = libraries / "libespeak-ng.so.1"
    link_library(shared, target / "release/libespeak_ng_capi.so")
    probe = libraries / "probe"
    compile_probe(c_home / "include", probe, [shared])
    return Engine(target / "release/espeak-ng-rs", probe, source, {"LD_LIBRARY_PATH": str(libraries)}, source)


def build_engines(options):
    reference = c_engine(options)
    return {"C": reference,
            "base": rust_engine(options.base, reference.source, options),
            "new": rust_engine(options.new, reference.source, options)}


# --- Running one row ------------------------------------------------------

def environment(engine):
    return {**os.environ, "ESPEAK_DATA_PATH": str(engine.data), **engine.env}


def execute(engine, command, timeout):
    try:
        done = subprocess.run(command, capture_output=True, env=environment(engine), timeout=timeout)
    except subprocess.TimeoutExpired:
        return "TIMEOUT"
    panic = "|PANIC" if b"panicked" in done.stderr else ""
    return done.stdout.decode("utf-8", "replace") + f"|rc={done.returncode}{panic}"


def run_wav(engine, command, text):
    with tempfile.TemporaryDirectory() as scratch:
        wav = Path(scratch) / "out.wav"
        status = execute(engine, [*command, "-w", str(wav), "--", text], 60)
        if status == "TIMEOUT":
            return status
        audio = wav.read_bytes() if wav.exists() else None
    if audio is None:
        return "NOFILE" + status
    return f"{len(audio)}:{hashlib.md5(audio, usedforsecurity=False).hexdigest()}{status}"


def run_row(engine, row, mode):
    if mode == "lib":
        text = row["text"].replace("\\", "\\\\")
        command = [str(engine.probe), row["lang"], row["ssml"], row["punct"], row["events"], text]
        return execute(engine, command, 120)
    command = [str(engine.cli), "-v", row["lang"], *row["args"]]
    if mode == "w":
        return run_wav(engine, command, row["text"])
    flag = "-x" if mode == "x" else "--ipa"
    return execute(engine, [*command, "-q", flag, "--", row["text"]], 60)


def crashed(output):
    return output == "TIMEOUT" or "|PANIC" in output or "|rc=-" in output


# --- Saved reference outputs ----------------------------------------------

def linked_files(engine):
    library = engine.cli.parent / "libespeak_ng_capi.so"
    return [engine.cli, engine.probe, *([library] if library.exists() else [])]


def reference_key(identity, engine):
    locale = sorted((name, value) for name, value in environment(engine).items()
                    if name == "LANG" or name.startswith("LC_"))
    voices = engine.data / "espeak-ng-data"
    data = sorted(path for path in voices.rglob("*") if path.is_file())
    digest = hashlib.sha256(json.dumps([identity, locale, [str(p.relative_to(voices)) for p in data]]).encode())
    for file in (Path(__file__), *linked_files(engine), *data):
        digest.update(hashlib.sha256(Path(file).read_bytes()).digest())
    return digest.hexdigest()


def output_key(row, mode):
    return hashlib.sha256(job_key(row, mode).encode()).hexdigest()


def read_outputs(path):
    known = {}
    if path.exists():
        for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
            try:
                key, output = json.loads(line)
                if isinstance(output, str):
                    known[key] = output
            except (ValueError, TypeError):
                continue
    return known


def end_torn_line(path):
    if path.exists() and path.stat().st_size > 0 and not path.read_bytes().endswith(b"\n"):
        with path.open("a", encoding="utf-8") as log:
            log.write("\n")


class Outputs:
    """The saved outputs of one reference build; `fresh` deletes them first."""

    def __init__(self, path, fresh=False):
        path.parent.mkdir(parents=True, exist_ok=True)
        if fresh:
            path.unlink(missing_ok=True)
        end_torn_line(path)
        self.path = path
        self.known = read_outputs(path)
        self.lock = threading.Lock()

    def store(self, key, output):
        with self.lock, self.path.open("a", encoding="utf-8") as log:
            self.known[key] = output
            log.write(json.dumps([key, output]) + "\n")


def is_saved(engine, row, mode):
    # The MBROLA program and voice files are outside the key, so their rows always run.
    if "mb-" in job_key(row, mode):
        return False
    return engine.outputs is not None and output_key(row, mode) in engine.outputs.known


def refresh_row(engine, row, mode):
    output = run_row(engine, row, mode)
    if engine.outputs and not crashed(output) and not output.startswith("NOFILE"):
        key = output_key(row, mode)
        if engine.outputs.known.get(key) != output:
            engine.outputs.store(key, output)
    return output


def recall_row(engine, row, mode):
    if is_saved(engine, row, mode):
        return engine.outputs.known[output_key(row, mode)]
    return refresh_row(engine, row, mode)


def with_saved_outputs(engines, options):
    identities = {"C": C_COMMIT}
    if not Path(options.base).is_dir():
        identities["base"] = engines["base"].source.name
    saved = {}
    for name, identity in identities.items():
        path = options.cache / "outputs" / f"{reference_key(identity, engines[name])}.jsonl"
        saved[name] = engines[name]._replace(outputs=Outputs(path, options.fresh))
    return {**engines, **saved}


def replace_text(path, text):
    """Writes `path` so that a process that dies midway leaves the old file or none."""
    partial = path.with_name(f"{path.name}.tmp")
    partial.write_text(text, encoding="utf-8")
    os.replace(partial, path)


def saved_engines(engines, options, report):
    """Applies `with_saved_outputs` and records a `--fresh` deletion, so a resume keeps outputs saved after it."""
    engines = with_saved_outputs(engines, options)
    if options.fresh:
        path = report / "run.json"
        saved = json.loads(path.read_text(encoding="utf-8"))
        replace_text(path, json.dumps({**saved, "discarded": True}))
    return engines


def verdict(out):
    if crashed(out["new"]) and not crashed(out["base"]):
        return "regression"
    if out["new"] == out["C"]:
        return "match" if out["base"] == out["C"] else "fixed"
    if out["base"] == out["C"]:
        return "regression"
    return "wrong-unchanged" if out["new"] == out["base"] else "wrong-changed"


def run_engines(engines, row, mode, run=run_row):
    return {name: run(engines[name], row, mode) for name in ENGINES}


def first_outputs(engines, row, mode):
    reused = [name for name in ENGINES if is_saved(engines[name], row, mode)]
    out = run_engines(engines, row, mode, recall_row)
    if out["new"] != out["base"]:
        # A saved output may be stale, so it cannot decide a row where new differs from base.
        out.update({name: refresh_row(engines[name], row, mode) for name in reused})
    return out


def compare(engines, row, mode):
    out = first_outputs(engines, row, mode)
    result = verdict(out)
    if result == "regression":
        # C seeds breath noise from the clock, so a difference must repeat to count.
        again = run_engines(engines, row, mode)
        varies = again["C"] != out["C"] and not crashed(out["new"])
        result = "unstable" if varies else result
    return {"row": row, "mode": mode, "verdict": result, "out": out}


def field(result):
    if result["mode"] != "lib":
        return result["mode"]
    return "lib-phoneme-events" if result["row"]["events"] == "2" else "lib"


# --- Comparison sets ------------------------------------------------------

def shard_of(jobs, shard):
    """Every count-th job of "index/count", or all of them without a shard."""
    if shard is None:
        return jobs
    try:
        index, count = (int(part) for part in shard.split("/"))
    except ValueError:
        index, count = 0, 0
    if not 1 <= index <= count:
        raise SetupError(f"--shard takes I/N with 1 <= I <= N, not {shard!r}")
    return jobs[index - 1::count]


def jobs_for(seed, options):
    langs = options.langs.split(",") if options.langs else rows.LANGS
    cli = [(row, mode) for row in rows.cli_rows(seed, options.rows, langs) for mode in CLI_MODES]
    lib = [(row, "lib") for row in rows.lib_rows(seed, options.lib_rows, langs)]
    return shard_of(cli + lib, options.shard)


def known_jobs():
    cli = [(row, mode) for row in rows.known_cli_rows() for mode in CLI_MODES]
    return cli + [(row, "lib") for row in rows.known_lib_rows()]


def known_jobs_for(options):
    return shard_of(known_jobs(), options.shard)


def job_key(row, mode):
    return json.dumps([row, mode], sort_keys=True)


def read_journal(path):
    done = {}
    if path.exists():
        for line in path.read_text(encoding="utf-8").splitlines():
            try:
                item = json.loads(line)
            except json.JSONDecodeError:
                continue
            done[job_key(item["row"], item["mode"])] = item
    return done


def compare_all(engines, jobs, workers, journal):
    done = read_journal(journal)
    lock = threading.Lock()
    end_torn_line(journal)
    with journal.open("a", encoding="utf-8") as log:

        def run(job):
            if job_key(*job) in done:
                return done[job_key(*job)]
            result = compare(engines, *job)
            with lock:
                log.write(json.dumps(result) + "\n")
                log.flush()
            return result

        with ThreadPoolExecutor(workers) as pool:
            return list(pool.map(run, jobs))


def table(results):
    names = ("rows", "match", "fixed", "regression", "wrong-changed", "wrong-unchanged", "unstable")
    counts = {}
    for result in results:
        counts.setdefault(field(result), Counter()).update(["rows", result["verdict"]])
    lines = [f"{'field':<20}" + "".join(f"{name:>17}" for name in names)]
    for name, count in sorted(counts.items()):
        lines.append(f"{name:<20}" + "".join(f"{count[key]:>17}" for key in names))
    return "\n".join(lines)


# --- Reproducers ----------------------------------------------------------

def shrink(text, still_fails):
    size = len(text) // 2
    while size:
        start = 0
        while start < len(text):
            trial = text[:start] + text[start + size:]
            if trial and still_fails(trial):
                text = trial
            else:
                start += size
        size //= 2
    return text


def repro_command(options, row, mode):
    text = row["text"].encode("unicode_escape").decode("ascii")
    command = ["python3", "-I", "tests/parity/parity.py", "one", "--base", options.base, "--new", options.new,
               "--mode", mode, "--lang", row["lang"], f"--text={text}"]
    command += [f"--arg={arg}" for arg in row["args"]]
    if mode == "lib":
        command += [f"--punct={row['punct']}", f"--ssml={row['ssml']}", f"--events={row['events']}"]
    return shlex.join(command)


def minimise(engines, options, result):
    row, mode = result["row"], result["mode"]
    text = shrink(row["text"], lambda trial: compare(engines, {**row, "text": trial}, mode)["verdict"] == "regression")
    small = {**row, "text": text}
    return {"field": field(result), "repro": repro_command(options, small, mode),
            "outputs": compare(engines, small, mode)["out"]}


def reproducers(engines, options, results):
    taken, chosen = Counter(), []
    for result in results:
        if result["verdict"] == "regression" and taken[field(result)] < options.shrink:
            taken[field(result)] += 1
            chosen.append(result)
    with ThreadPoolExecutor(options.jobs) as pool:
        found = pool.map(lambda result: minimise(engines, options, result), chosen)
        return list({item["repro"]: item for item in found}.values())


# --- Timing ---------------------------------------------------------------

def cpu_seconds(engine, command, limit=600):
    process = subprocess.Popen(command, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                               env=environment(engine))
    timer = threading.Timer(limit, process.kill)
    timer.start()
    _, status, usage = os.wait4(process.pid, 0)
    timer.cancel()
    process.returncode = os.waitstatus_to_exitcode(status)
    return round(usage.ru_utime + usage.ru_stime, 2) if process.returncode == 0 else float("inf")


def time_shape(engines, shape, scratch):
    name, lang, args, unit = shape
    times = {}
    for size in SIZES:
        path = scratch / f"{name}-{size}.txt"
        path.write_text(unit * size, encoding="utf-8")
        for build in ("base", "new"):
            command = [str(engines[build].cli), "-v", lang, *args, "-q", "-x", "-f", str(path)]
            times[f"{build}-{size}"] = cpu_seconds(engines[build], command)
    return {"shape": name, **times, "problem": timing_problem(times)}


def superlinear(times, build):
    small, large = (times[f"{build}-{size}"] for size in SIZES)
    # Four times the input; twice that growth is the tolerance for noise.
    return large > 1.0 and large > 8 * max(small, 0.05)


def timing_problem(times):
    large = SIZES[1]
    if float("inf") in (times[f"new-{size}"] for size in SIZES):
        return "new build failed or hit the time limit"
    if superlinear(times, "new") and not superlinear(times, "base"):
        return "super-linear growth introduced"
    if times[f"new-{large}"] > max(1.0, 2 * times[f"base-{large}"]):
        return "more than twice as slow as base and over 1.0 s"
    return ""


def timings(engines):
    results = []
    with tempfile.TemporaryDirectory() as scratch:
        for shape in rows.SHAPES:
            results.append(time_shape(engines, shape, Path(scratch)))
            print(json.dumps(results[-1]), flush=True)
    return results


# --- Gates ----------------------------------------------------------------

def raised(old, new, path=""):
    """The ceilings of new that are above old, and the keys of old that new dropped."""
    if isinstance(new, dict):
        old = old if isinstance(old, dict) else {}
        removed = [f"{path}/{key}: removed" for key in old if key not in new]
        return removed + [item for key, value in new.items()
                          for item in raised(old.get(key), value, f"{path}/{key}")]
    if isinstance(new, (int, float)) and isinstance(old, (int, float)) and new > old:
        return [f"{path}: {old} -> {new}"]
    return []


def raised_ceilings(engines):
    found = []
    for name in ("golden/ceilings.json", "golden/wav_ceilings.json", "lint/ceilings.json"):
        paths = [engines[build].source / "tests" / name for build in ("base", "new")]
        if paths[0].exists() and not paths[1].exists():
            found.append(f"{name}: removed")
        elif all(path.exists() for path in paths):
            old, new = (json.loads(path.read_text()) for path in paths)
            found += raised(old, new, name)
    return found


def run_gate(source, name, command, report):
    log = report / f"gate-{name}.log"
    with log.open("wb") as output:
        done = subprocess.run(command, cwd=source, stdout=output, stderr=subprocess.STDOUT,
                              env={**os.environ, "CARGO_TARGET_DIR": str(source / "target")})
    print(f"gate {name}: exit {done.returncode} ({log})", flush=True)
    return {"gate": name, "exit": done.returncode, "log": str(log)}


def test_gates():
    workspace = ["cargo", "test", *TEST_OPTIONS, "--workspace"]
    if not shutil.which("cargo-nextest"):
        return [("tests", workspace)]
    # Each capi test process rebuilds one shared probe path, so nextest's process per test races on it.
    return [("tests", ["cargo", "nextest", "run", *TEST_OPTIONS, "--workspace", "--exclude", CAPI]),
            ("capi-tests", ["cargo", "test", *TEST_OPTIONS, "-p", CAPI]),
            ("doctests", [*workspace, "--doc"])]


def ceilings_gate(engines):
    higher = raised_ceilings(engines)
    print(f"gate ceilings: {higher or 'none raised'}", flush=True)
    return {"gate": "ceilings", "exit": int(bool(higher)), "raised": higher}


def gate_results(engines, report, which):
    commands = [] if which == "ceilings" else [*test_gates(), *GATES]
    results = [run_gate(engines["new"].source, name, command, report) for name, command in commands]
    return results + [ceilings_gate(engines)]


# --- Commands -------------------------------------------------------------

def checkpoint(report, name, produce):
    path = report / f"stage-{name}.json"
    if path.exists():
        print(f"stage {name}: reused from {path}", flush=True)
        return json.loads(path.read_text(encoding="utf-8"))
    value = produce()
    replace_text(path, json.dumps(value, ensure_ascii=False))
    return value


def run_comparisons(engines, options, summary, report):
    summary["known"] = compare_all(engines, known_jobs_for(options), options.jobs, report / "rows-known.jsonl")
    print("\nknown cases\n" + table(summary["known"]), flush=True)
    results = list(summary["known"])
    for seed in options.seeds.split(","):
        batch = compare_all(engines, jobs_for(seed, options), options.jobs, report / f"rows-seed-{seed}.jsonl")
        print(f"\nseed {seed}\n" + table(batch), flush=True)
        results += batch
    summary["total"] = table(results)
    summary["regressions"] = reproducers(engines, options, results)
    summary["regression_rows"] = sum(result["verdict"] == "regression" for result in results)


def open_cases(known):
    return sorted({f"{r['row']['name']} [{r['mode']}] {r['verdict']}"
                   for r in known if r["verdict"] not in ("match", "fixed")})


def print_findings(summary):
    print("\nknown cases that differ from C:")
    print("\n".join(open_cases(summary["known"])) or "none")
    print(f"\nregression rows: {summary['regression_rows']}")
    for item in summary["regressions"]:
        print(f"\n[{item['field']}] {item['repro']}")
        for name in ENGINES:
            print(f"  {name:<5}{item['outputs'][name][-300:]!r}")


def failed(summary):
    return bool(summary["regression_rows"]
                or any(shape["problem"] for shape in summary.get("timings", []))
                or any(gate["exit"] for gate in summary.get("gates", [])))


SAVED = ("base", "new", "repo", "espeak_repo", "c_build", "c_src",
         "seeds", "rows", "lib_rows", "langs", "shrink", "perf", "gates", "fresh", "shard")
PATHS = ("repo", "c_build", "c_src")


def with_added_defaults(saved):
    """A saved run, with the arguments that did not exist when it was started."""
    return {"fresh": False, "shard": None, **saved}


def tree_digest(source):
    listing = subprocess.run(["git", "-C", str(source), "ls-files", "-co", "--exclude-standard", "-z"],
                             capture_output=True)
    if listing.returncode == 0:
        names = sorted(name for name in listing.stdout.decode("utf-8", "replace").split("\0") if name)
    else:
        names = sorted(str(path.relative_to(source)) for path in source.rglob("*")
                       if path.is_file() and not {"target", ".git"} & set(path.parts))
    digest = hashlib.sha256()
    for name in names:
        path = source / name
        if path.is_file():
            digest.update(name.encode() + b"\0" + path.read_bytes() + b"\0")
    return digest.hexdigest()


def pin(spec, options):
    if Path(spec).is_dir():
        return ["tree", tree_digest(Path(spec))]
    commit = sh(["git", "-C", options.repo, "rev-parse", "--verify", f"{spec}^{{commit}}"]).decode().strip()
    return ["commit", commit]


def apply_pins(options, report, pins):
    changed = []
    for name in ("base", "new"):
        kind, value = pins[name]
        spec = getattr(options, name)
        if kind == "commit":
            setattr(options, name, value)
        elif tree_digest(Path(spec)) != value:
            changed.append(spec)
    if changed and not options.force:
        raise SetupError(f"{', '.join(changed)} changed since run {report.name} started; "
                         "start a new run, or pass --force to continue anyway")
    return changed


def find_report(options):
    named = options.cache / "reports" / options.resume
    if named.is_dir():
        return named
    if Path(options.resume).is_dir():
        return Path(options.resume)
    raise SetupError(f"no run '{options.resume}' under {options.cache / 'reports'}; list them with: parity.py runs")


def given_flag(key, given):
    return "--ceilings" if given == "ceilings" else f"--{key.replace('_', '-')}"


def restore(options):
    report = find_report(options)
    path = report / "run.json"
    if not path.exists():
        raise SetupError(f"{report} holds no saved run")
    saved = with_added_defaults(json.loads(path.read_text(encoding="utf-8")))
    for key in SAVED:
        recorded = saved[key]
        value = Path(recorded) if key in PATHS and recorded else recorded
        given = getattr(options, key)
        if given != options.defaults[key] and given != value:
            raise SetupError(f"{given_flag(key, given)} conflicts with run {report.name}; "
                             "drop it or start a new run")
        setattr(options, key, value)
    if saved.get("discarded"):
        options.fresh = False
    if "pins" not in saved:
        raise SetupError(f"run {report.name} has no pins; start a new run")
    changed = apply_pins(options, report, saved["pins"])
    if changed:
        print(f"warning: {', '.join(changed)} changed since the run started; rows finished earlier "
              "came from the old tree, so the result is not guaranteed", file=sys.stderr, flush=True)
        replace_text(path, json.dumps({**saved, "forced": True}))
    options.forced = bool(saved.get("forced") or changed)
    return report


def start(options):
    if options.resume:
        return restore(options)
    if not (options.base and options.new):
        raise SetupError("--base and --new are required unless --resume is given")
    report = options.cache / "reports" / f"{time.strftime('%Y%m%d-%H%M%S')}-{os.getpid()}"
    report.mkdir(parents=True)
    saved = {key: str(getattr(options, key)) if key in PATHS and getattr(options, key) else getattr(options, key)
             for key in SAVED}
    saved["pins"] = {name: pin(getattr(options, name), options) for name in ("base", "new")}
    replace_text(report / "run.json", json.dumps(saved))
    return report


def command_runs(options):
    for report in sorted((options.cache / "reports").glob("*/run.json")):
        saved = json.loads(report.read_text(encoding="utf-8"))
        state = "done" if (report.parent / "report.json").exists() else "unfinished"
        forced = "  forced" if saved.get("forced") else ""
        print(f"{report.parent.name}  {state:<10}  {saved['base']} -> {saved['new']}  seeds {saved['seeds']}{forced}")
    return 0


def verdict_note(options):
    ceilings = " (ceilings only: tests, clippy, golden checks and self-tests not run)" if options.gates == "ceilings" else ""
    forced = " (forced resume, not guaranteed)" if getattr(options, "forced", False) else ""
    return ceilings + forced


def command_run(options):
    report = start(options)
    print(f"run {report.name}; to continue it: parity.py run --resume {report.name}", flush=True)
    engines = saved_engines(build_engines(options), options, report)
    summary = {"arguments": {key: str(value) for key, value in vars(options).items() if key != "defaults"}}
    run_comparisons(engines, options, summary, report)
    if options.perf:
        summary["timings"] = checkpoint(report, "timings", lambda: timings(engines))
    if options.gates:
        summary["gates"] = checkpoint(report, "gates", lambda: gate_results(engines, report, options.gates))
    replace_text(report / "report.json", json.dumps(summary, ensure_ascii=False, indent=1))
    print_findings(summary)
    result = "FINDINGS" if failed(summary) else "CLEAN"
    print(f"\nreport: {report / 'report.json'}\nverdict: {result}{verdict_note(options)}")
    return int(failed(summary))


def command_one(options):
    if not (options.base and options.new):
        raise SetupError("--base and --new are required")
    engines = build_engines(options)
    text = options.text.encode("latin-1", "backslashreplace").decode("unicode_escape")
    row = {"lang": options.lang, "args": options.arg, "text": text,
           "ssml": options.ssml, "punct": options.punct, "events": options.events}
    result = compare(engines, row, options.mode)
    for name in ENGINES:
        print(f"{name:<5}{result['out'][name]!r}")
    print(f"verdict: {result['verdict']}")
    return int(result["verdict"] == "regression")


def parse_arguments():
    shared = argparse.ArgumentParser(add_help=False)
    shared.add_argument("--base", help="git ref or source directory")
    shared.add_argument("--new", help="git ref or source directory")
    shared.add_argument("--repo", type=Path, default=HERE.parents[1], help="repository that resolves refs")
    shared.add_argument("--cache", type=Path, default=Path.home() / ".cache/espeak-parity")
    shared.add_argument("--espeak-repo", default=Settings.from_env().espeak_repo, help="clone of C espeak-ng")
    shared.add_argument("--c-build", type=Path, help="existing CMake build directory of C, imported once")
    shared.add_argument("--c-src", type=Path, help="source tree of --c-build")
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    run = commands.add_parser("run", parents=[shared])
    add_run_arguments(run)
    add_one_arguments(commands.add_parser("one", parents=[shared]))
    listing = commands.add_parser("runs", help="list saved runs")
    listing.add_argument("--cache", type=Path, default=shared.get_default("cache"))
    listing.set_defaults(handler=command_runs)
    options = parser.parse_args()
    options.defaults = vars(run.parse_args([]))
    return options


def add_run_arguments(run):
    run.add_argument("--seeds", default="9101,9202")
    run.add_argument("--rows", type=int, default=6000, help="CLI rows per seed")
    run.add_argument("--lib-rows", type=int, default=6000, help="library rows per seed")
    run.add_argument("--langs", help="comma-separated voices")
    run.add_argument("--shard", metavar="I/N", help="run part I of N of the rows; the N parts cover every row")
    run.add_argument("--jobs", type=int, default=max(1, os.cpu_count() - 2))
    run.add_argument("--shrink", type=int, default=15, help="regressions to minimise per field")
    run.add_argument("--resume", metavar="RUN_ID",
                     help="continue a saved run by id (see 'runs'), reusing its finished rows and stages; "
                          "its saved arguments apply")
    run.add_argument("--force", action="store_true",
                     help="with --resume, continue although a source directory changed (result not guaranteed)")
    run.add_argument("--fresh", action="store_true", help="discard the saved C and base outputs first")
    run.add_argument("--perf", action="store_true", help="time the repetition shapes")
    gating = run.add_mutually_exclusive_group()
    gating.add_argument("--gates", action="store_true", help="run tests, clippy, golden checks and self-tests on --new")
    gating.add_argument("--ceilings", dest="gates", action="store_const", const="ceilings",
                        help="of the gates, only check that no ceiling rose above --base")
    run.set_defaults(handler=command_run)


def add_one_arguments(one):
    one.add_argument("--mode", choices=(*CLI_MODES, "lib"), required=True)
    one.add_argument("--lang", default="en")
    one.add_argument("--text", required=True, help="Python escapes are decoded")
    one.add_argument("--arg", action="append", default=[], help="CLI option, repeatable")
    one.add_argument("--punct", default="-")
    one.add_argument("--ssml", default="0")
    one.add_argument("--events", default="0")
    one.set_defaults(handler=command_one)


def main():
    options = parse_arguments()
    try:
        return options.handler(options)
    except SetupError as error:
        print(f"setup failed: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
