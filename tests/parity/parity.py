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
GATES = (
    ("tests", ["cargo", "test", "--release", "--locked", "--no-fail-fast", "--workspace"]),
    ("clippy", ["cargo", "clippy", "--locked", "--workspace", "--all-targets", "--", "-D", "warnings"]),
    ("golden", [sys.executable, "-I", "tests/golden/check.py"]),
    ("ratchet-selftest", [sys.executable, "-I", "tests/golden/test_ratchet.py"]),
    ("wav-events-selftest", [sys.executable, "-I", "tests/golden/test_wav_events.py"]),
    ("tools-selftest", [sys.executable, "-I", "tests/golden/test_tools.py"]),
    ("wav-events", [sys.executable, "-I", "tests/golden/wav_events.py"]),
)

Engine = namedtuple("Engine", "cli probe data env source")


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
    sh(["gcc", "-O1", "-I", include, "-o", output, HERE / "probe.c", *libraries])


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


def rust_engine(spec, c_home, options):
    source = rust_source(spec, options)
    target = source / "target"
    print(f"building {spec} in {source}", flush=True)
    sh(["cargo", "build", "--release", "--locked", *package_args(source)],
       cwd=source, env={**os.environ, "CARGO_TARGET_DIR": str(target)})
    libraries = target / "parity-lib"
    libraries.mkdir(exist_ok=True)
    shared = libraries / "libespeak-ng.so.1"
    shared.unlink(missing_ok=True)
    shared.symlink_to(target / "release/libespeak_ng_capi.so")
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


def verdict(out):
    if crashed(out["new"]) and not crashed(out["base"]):
        return "regression"
    if out["new"] == out["C"]:
        return "match" if out["base"] == out["C"] else "fixed"
    if out["base"] == out["C"]:
        return "regression"
    return "wrong-unchanged" if out["new"] == out["base"] else "wrong-changed"


def compare(engines, row, mode):
    out = {name: run_row(engines[name], row, mode) for name in ENGINES}
    result = verdict(out)
    if result == "regression":
        # C seeds breath noise from the clock, so a difference must repeat to count.
        again = {name: run_row(engines[name], row, mode) for name in ENGINES}
        varies = again["C"] != out["C"] and not crashed(out["new"])
        result = "unstable" if varies else result
    return {"row": row, "mode": mode, "verdict": result, "out": out}


def field(result):
    if result["mode"] != "lib":
        return result["mode"]
    return "lib-phoneme-events" if result["row"]["events"] == "2" else "lib"


# --- Comparison sets ------------------------------------------------------

def jobs_for(seed, options):
    langs = options.langs.split(",") if options.langs else rows.LANGS
    cli = [(row, mode) for row in rows.cli_rows(seed, options.rows, langs) for mode in CLI_MODES]
    lib = [(row, "lib") for row in rows.lib_rows(seed, options.lib_rows, langs)]
    return cli + lib


def known_jobs():
    cli = [(row, mode) for row in rows.known_cli_rows() for mode in CLI_MODES]
    return cli + [(row, "lib") for row in rows.known_lib_rows()]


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
    torn = journal.exists() and journal.stat().st_size > 0 and not journal.read_bytes().endswith(b"\n")
    with journal.open("a", encoding="utf-8") as log:
        log.write("\n" if torn else "")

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
    command = ["python3", "-I", str(HERE / "parity.py"), "one", "--base", options.base, "--new", options.new,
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


def gates(engines, report):
    results = [run_gate(engines["new"].source, name, command, report) for name, command in GATES]
    higher = raised_ceilings(engines)
    print(f"gate ceilings: {higher or 'none raised'}", flush=True)
    return results + [{"gate": "ceilings", "exit": int(bool(higher)), "raised": higher}]


# --- Commands -------------------------------------------------------------

def checkpoint(report, name, produce):
    path = report / f"stage-{name}.json"
    if path.exists():
        print(f"stage {name}: reused from {path}", flush=True)
        return json.loads(path.read_text(encoding="utf-8"))
    value = produce()
    path.write_text(json.dumps(value, ensure_ascii=False), encoding="utf-8")
    return value


def run_comparisons(engines, options, summary, report):
    summary["known"] = compare_all(engines, known_jobs(), options.jobs, report / "rows-known.jsonl")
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
         "seeds", "rows", "lib_rows", "langs", "shrink", "perf", "gates")
PATHS = ("repo", "c_build", "c_src")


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


def restore(options):
    report = find_report(options)
    path = report / "run.json"
    if not path.exists():
        raise SetupError(f"{report} holds no saved run")
    saved = json.loads(path.read_text(encoding="utf-8"))
    for key in SAVED:
        value = Path(saved[key]) if key in PATHS and saved[key] else saved[key]
        given = getattr(options, key)
        if given != options.defaults[key] and given != value:
            raise SetupError(f"--{key.replace('_', '-')} conflicts with run {report.name}; "
                             "drop it or start a new run")
        setattr(options, key, value)
    if "pins" not in saved:
        raise SetupError(f"run {report.name} has no pins; start a new run")
    changed = apply_pins(options, report, saved["pins"])
    if changed:
        print(f"warning: {', '.join(changed)} changed since the run started; rows finished earlier "
              "came from the old tree, so the result is not guaranteed", file=sys.stderr, flush=True)
        path.write_text(json.dumps({**saved, "forced": True}), encoding="utf-8")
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
    (report / "run.json").write_text(json.dumps(saved), encoding="utf-8")
    return report


def command_runs(options):
    for report in sorted((options.cache / "reports").glob("*/run.json")):
        saved = json.loads(report.read_text(encoding="utf-8"))
        state = "done" if (report.parent / "report.json").exists() else "unfinished"
        forced = "  forced" if saved.get("forced") else ""
        print(f"{report.parent.name}  {state:<10}  {saved['base']} -> {saved['new']}  seeds {saved['seeds']}{forced}")
    return 0


def command_run(options):
    report = start(options)
    print(f"run {report.name}; to continue it: parity.py run --resume {report.name}", flush=True)
    engines = build_engines(options)
    summary = {"arguments": {key: str(value) for key, value in vars(options).items() if key != "defaults"}}
    run_comparisons(engines, options, summary, report)
    if options.perf:
        summary["timings"] = checkpoint(report, "timings", lambda: timings(engines))
    if options.gates:
        summary["gates"] = checkpoint(report, "gates", lambda: gates(engines, report))
    (report / "report.json").write_text(json.dumps(summary, ensure_ascii=False, indent=1), encoding="utf-8")
    print_findings(summary)
    note = " (forced resume, not guaranteed)" if getattr(options, "forced", False) else ""
    print(f"\nreport: {report / 'report.json'}\nverdict: {'FINDINGS' if failed(summary) else 'CLEAN'}{note}")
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
    run.add_argument("--jobs", type=int, default=max(1, os.cpu_count() - 2))
    run.add_argument("--shrink", type=int, default=15, help="regressions to minimise per field")
    run.add_argument("--resume", metavar="RUN_ID",
                     help="continue a saved run by id (see 'runs'), reusing its finished rows and stages; "
                          "its saved arguments apply")
    run.add_argument("--force", action="store_true",
                     help="with --resume, continue although a source directory changed (result not guaranteed)")
    run.add_argument("--perf", action="store_true", help="time the repetition shapes")
    run.add_argument("--gates", action="store_true", help="run tests, clippy and golden checks on --new")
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
