"""Self-test: the comparison tools fail when the engine or their input fails.

    python3 -I tests/golden/test_tools.py
"""
import argparse
import contextlib
import importlib.util
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))


def load(*parts):
    path = os.path.join(ROOT, *parts)
    spec = importlib.util.spec_from_file_location(os.path.splitext(parts[-1])[0], path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def write(path, text, mode=0o644):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as f:
        f.write(text)
    os.chmod(path, mode)
    return path


def engine(directory, body):
    return write(os.path.join(directory, "build", "src", "espeak-ng"), "#!/bin/sh\n" + body, 0o755)


class FailedEngine(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.dir = self.temporary.name

    def test_sweep_record_marks_and_reports_a_nonzero_exit(self):
        sweep = load("scripts", "oracle_sweep.py")
        sweep.corpus = lambda upstream: [("en", "a")]
        engine(self.dir, "echo partial\nexit 3\n")
        out = os.path.join(self.dir, "out.txt")
        args = argparse.Namespace(oracle=True, upstream=self.dir, out=out, data=self.dir)
        with contextlib.redirect_stdout(io.StringIO()), self.assertRaises(SystemExit) as stop:
            sweep.record(args)
        self.assertNotIn(stop.exception.code, (0, None))
        self.assertIn("<ERROR exit 3", sweep.load(out)[("en", "a")])

    def test_render_fails_when_only_the_text_run_fails(self):
        binary = engine(self.dir, 'case "$*" in *--ipa*) exit 3 ;; esac\n')
        corpus = write(os.path.join(self.dir, "corpus.tsv"), "en\ta\n")
        done = subprocess.run(
            [sys.executable, "-I", os.path.join(ROOT, "tests", "audio_parity", "render.py"),
             "--engine", "c", "--c-bin", binary, "--c-data", self.dir,
             "--out", os.path.join(self.dir, "out"), "--corpus", corpus],
            capture_output=True, text=True, timeout=60)
        self.assertEqual(done.returncode, 1, done.stdout + done.stderr)
        self.assertIn("1 failed ['0001']", done.stdout)

    def test_gaps_refuses_captures_of_different_length(self):
        gaps = load("tests", "golden", "gaps.py")
        row = ["a", "ipa", "x"]
        for base, rust in (([row, row], [row]), ([row], [row, row])):
            with self.assertRaises(ValueError):
                gaps.diff_rows(base, rust)

    def test_gaps_refuses_captures_of_different_inputs(self):
        gaps = load("tests", "golden", "gaps.py")
        with self.assertRaises(ValueError):
            gaps.diff_rows([["a", "ipa", "x"]], [["b", "ipa", "x"]])


class ParityGates(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.dir = Path(self.temporary.name)
        self.parity = load("tests", "parity", "parity.py")

    def engines(self, base, new):
        builds = {}
        for name, ceiling in (("base", base), ("new", new)):
            write(str(self.dir / name / "tests" / "lint" / "ceilings.json"), json.dumps({"unwrap": ceiling}))
            builds[name] = self.parity.Engine(None, None, None, {}, self.dir / name)
        return builds

    def gate_results(self, which, new=1):
        ran = []
        self.parity.run_gate = lambda source, name, *given: ran.append(name) or {"gate": name, "exit": 0}
        with contextlib.redirect_stdout(io.StringIO()):
            results = self.parity.gate_results(self.engines(1, new), self.dir, which)
        return ran, results

    def parse(self, *flags):
        with mock.patch.object(sys, "argv", ["parity.py", "run", *flags]):
            return self.parity.parse_arguments().gates

    def test_ceilings_only_runs_no_command_and_reports_a_raised_ceiling(self):
        ran, results = self.gate_results("ceilings", new=2)
        self.assertEqual(ran, [])
        self.assertEqual([(result["gate"], result["exit"]) for result in results], [("ceilings", 1)])

    def test_all_gates_still_include_the_ceilings(self):
        ran, results = self.gate_results(True)
        self.assertIn("tests", ran)
        self.assertIn("clippy", ran)
        self.assertEqual(results[-1]["gate"], "ceilings")

    def test_the_verdict_says_when_only_the_ceilings_ran(self):
        notes = [self.parity.verdict_note(argparse.Namespace(gates=which)) for which in (False, True, "ceilings")]
        self.assertEqual(notes[:2], ["", ""])
        self.assertIn("ceilings only", notes[2])

    def test_a_resume_conflict_names_the_flag_that_was_given(self):
        self.assertEqual(self.parity.given_flag("gates", "ceilings"), "--ceilings")
        self.assertEqual(self.parity.given_flag("gates", True), "--gates")
        self.assertEqual(self.parity.given_flag("c_build", Path("x")), "--c-build")

    def test_the_flags_choose_the_gates(self):
        self.assertEqual((self.parse(), self.parse("--gates"), self.parse("--ceilings")), (False, True, "ceilings"))

    def test_gates_and_ceilings_exclude_each_other(self):
        with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
            self.parse("--gates", "--ceilings")

    def test_nextest_runs_the_tests_and_cargo_keeps_the_doctests(self):
        with mock.patch.object(self.parity.shutil, "which", return_value="/bin/cargo-nextest"):
            commands = dict(self.parity.test_gates())
        self.assertEqual(commands["tests"][:3], ["cargo", "nextest", "run"])
        self.assertIn("--doc", commands["doctests"])
        self.assertEqual(commands["tests"][-2:], ["--exclude", "espeak-ng-oxide-capi"])
        self.assertEqual(commands["capi-tests"][:2], ["cargo", "test"])
        self.assertEqual(commands["capi-tests"][-2:], ["-p", "espeak-ng-oxide-capi"])

    def test_without_nextest_cargo_runs_every_test(self):
        with mock.patch.object(self.parity.shutil, "which", return_value=None):
            commands = dict(self.parity.test_gates())
        self.assertEqual(list(commands), ["tests"])
        self.assertEqual(commands["tests"][:2], ["cargo", "test"])
        self.assertNotIn("--doc", commands["tests"])


class ParityReferenceOutputs(unittest.TestCase):
    ROW = {"lang": "en", "args": [], "text": "a"}

    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.dir = Path(self.temporary.name)
        self.parity = load("tests", "parity", "parity.py")
        self.ran = self.dir / "ran"

    def build(self, name, says="same", end="exit 0"):
        script = f'#!/bin/sh\necho {name} >> "{self.ran}"\necho {says}\n{end}\n'
        cli = Path(write(str(self.dir / name / "espeak-ng"), script, 0o755))
        return self.parity.Engine(cli, cli, self.dir / "data", {}, self.dir)

    def cached(self, engine, name):
        key = self.parity.reference_key(name, engine)
        return engine._replace(outputs=self.parity.Outputs(self.dir / "outputs" / key))

    def seed(self, engines, **saved):
        key = self.parity.output_key(self.ROW, "x")
        for name, output in saved.items():
            engines[name].outputs.store(key, output)
        return engines

    def compare(self, engines):
        self.ran.write_text("")
        result = self.parity.compare(engines, self.ROW, "x")
        return result["verdict"], sorted(self.ran.read_text().split())

    def engines(self, **builds):
        built = {name: builds.get(name) or self.build(name) for name in ("C", "base", "new")}
        return {**built, **{name: self.cached(built[name], name) for name in ("C", "base")}}

    def test_a_second_run_executes_only_the_new_build(self):
        self.assertEqual(self.compare(self.engines()), ("match", ["C", "base", "new"]))
        self.assertEqual(self.compare(self.engines()), ("match", ["new"]))

    def test_stale_saved_outputs_do_not_invent_a_regression(self):
        engines = self.seed(self.engines(), C="stale|rc=0", base="stale|rc=0")
        self.assertEqual(self.compare(engines)[0], "match")

    def test_a_stale_saved_output_does_not_hide_a_regression(self):
        engines = self.seed(self.engines(new=self.build("new", says="broken")), C="same\n|rc=0", base="stale|rc=0")
        self.assertEqual(self.compare(engines)[0], "regression")
        self.assertEqual(self.engines()["base"].outputs.known[self.parity.output_key(self.ROW, "x")], "same\n|rc=0")

    def test_the_live_check_keeps_the_failure_of_the_new_build(self):
        flaky = self.build("new", end=f'[ -e "{self.dir}/once" ] && exit 0; touch "{self.dir}/once"; kill -9 $$')
        engines = self.seed(self.engines(new=flaky), C="same\n|rc=0", base="same\n|rc=0")
        self.assertEqual(self.compare(engines)[0], "regression")

    def test_a_first_run_executes_each_reference_once(self):
        builds = {name: self.build(name, says=name) for name in ("C", "base", "new")}
        self.assertEqual(self.compare(self.engines(**builds)), ("wrong-changed", ["C", "base", "new"]))

    def test_a_missing_wav_is_not_saved(self):
        engine = self.engines()["C"]
        self.assertTrue(self.parity.recall_row(engine, self.ROW, "w").startswith("NOFILE"))
        self.assertEqual(engine.outputs.known, {})

    def test_only_a_change_to_the_voice_data_changes_the_key(self):
        dictionary = str(self.dir / "data" / "espeak-ng-data" / "dict")
        write(dictionary, "one")
        engine = self.build("C")
        before = self.parity.reference_key("C", engine)
        write(str(self.dir / "data" / "target" / "build.log"), "noise")
        self.assertEqual(self.parity.reference_key("C", engine), before)
        write(dictionary, "two")
        self.assertNotEqual(self.parity.reference_key("C", engine), before)

    def test_an_unchanged_output_is_not_appended_again(self):
        engine = self.engines()["C"]
        for _ in range(2):
            self.parity.refresh_row(engine, self.ROW, "x")
        self.assertEqual(len(engine.outputs.path.read_text().splitlines()), 1)

    def restored(self, drop):
        report = self.dir / "cache" / "reports" / "run"
        saved = {key: None for key in self.parity.SAVED if key != drop}
        saved["pins"] = {name: ["commit", name] for name in ("base", "new")}
        write(str(report / "run.json"), json.dumps(saved))
        defaults = {key: False if key == "fresh" else None for key in self.parity.SAVED}
        options = argparse.Namespace(cache=self.dir / "cache", resume="run", force=False,
                                     defaults=defaults, **defaults)
        self.parity.restore(options)
        return options

    def test_a_run_saved_before_fresh_existed_resumes(self):
        self.assertIs(self.restored("fresh").fresh, False)

    def test_a_run_missing_another_setting_is_not_resumed_with_defaults(self):
        with self.assertRaises(KeyError):
            self.restored("seeds")

    def test_a_torn_or_foreign_line_does_not_lose_the_next_output(self):
        path = Path(write(str(self.dir / "torn.jsonl"), '5\n["half'))
        self.parity.Outputs(path).store("key", "value")
        self.assertEqual(self.parity.Outputs(path).known, {"key": "value"})

    def saved_references(self, base, fresh=False):
        source = self.dir / "0123abcd"
        source.mkdir(exist_ok=True)
        engines = {name: self.build(name)._replace(source=source) for name in ("C", "base", "new")}
        options = argparse.Namespace(base=base, cache=self.dir / "cache", fresh=fresh)
        return self.parity.with_saved_outputs(engines, options)

    def test_only_committed_references_are_saved(self):
        committed = self.saved_references("origin/main")
        self.assertEqual([bool(committed[name].outputs) for name in ("C", "base", "new")], [True, True, False])
        self.assertIsNone(self.saved_references(str(self.dir))["base"].outputs)

    def test_fresh_discards_saved_outputs_it_does_not_rerun(self):
        stored = self.saved_references("origin/main")["C"].outputs
        stored.store("key", "bad")
        stored.store("not rerun", "bad")
        fresh = self.saved_references("origin/main", fresh=True)["C"].outputs
        self.assertEqual(fresh.known, {})
        fresh.store("key", "good")
        self.assertEqual(self.saved_references("origin/main")["C"].outputs.known, {"key": "good"})

    def fresh_run(self):
        report = self.dir / "cache" / "reports" / "run"
        saved = {key: None for key in self.parity.SAVED}
        saved.update(base="origin/main", fresh=True, pins={name: ["commit", name] for name in ("base", "new")})
        write(str(report / "run.json"), json.dumps(saved))
        return report

    def resumed_references(self, report):
        defaults = {key: False if key == "fresh" else None for key in self.parity.SAVED}
        options = argparse.Namespace(cache=self.dir / "cache", resume="run", force=False,
                                     defaults=defaults, **defaults)
        self.parity.restore(options)
        source = self.dir / "0123abcd"
        source.mkdir(exist_ok=True)
        engines = {name: self.build(name)._replace(source=source) for name in ("C", "base", "new")}
        return self.parity.saved_engines(engines, options, report)["C"].outputs

    def test_resuming_a_fresh_run_keeps_what_it_has_saved(self):
        report = self.fresh_run()
        self.saved_references("origin/main")["C"].outputs.store("old", "bad")
        first = self.resumed_references(report)
        self.assertEqual(first.known, {})
        first.store("key", "good")
        self.assertEqual(self.resumed_references(report).known, {"key": "good"})

    @contextlib.contextmanager
    def dying_write(self):
        whole = Path.write_text

        def half(path, text, **options):
            whole(path, text[:len(text) // 2], **options)
            raise KeyboardInterrupt

        with mock.patch.object(Path, "write_text", half), self.assertRaises(KeyboardInterrupt):
            yield

    def test_a_death_while_recording_a_fresh_deletion_keeps_the_run_record(self):
        report = self.fresh_run()
        before = (report / "run.json").read_text()
        with self.dying_write():
            self.resumed_references(report)
        self.assertEqual((report / "run.json").read_text(), before)

    def test_a_death_while_recording_a_forced_resume_keeps_the_run_record(self):
        report = self.fresh_run()
        before = (report / "run.json").read_text()
        self.parity.apply_pins = lambda *given: ["new"]
        with self.dying_write(), contextlib.redirect_stderr(io.StringIO()):
            self.resumed_references(report)
        self.assertEqual((report / "run.json").read_text(), before)

    def test_a_death_while_saving_a_stage_leaves_no_partial_stage(self):
        with self.dying_write():
            self.parity.checkpoint(self.dir, "rows", lambda: ["row"])
        self.assertEqual(self.parity.checkpoint(self.dir, "rows", lambda: ["again"]), ["again"])

    def test_a_death_while_starting_a_run_leaves_the_runs_listable(self):
        self.parity.pin = lambda *given: ["commit", "pinned"]
        settings = {key: None for key in self.parity.SAVED}
        settings.update(base="origin/main", new="HEAD")
        options = argparse.Namespace(cache=self.dir / "cache", resume=None, **settings)
        with self.dying_write():
            self.parity.start(options)
        self.assertEqual(self.parity.command_runs(options), 0)

    def test_a_death_while_writing_the_report_leaves_the_run_unfinished(self):
        report = self.fresh_run()
        self.parity.start = lambda options: report
        self.parity.build_engines = self.parity.saved_engines = lambda *given: {}
        self.parity.run_comparisons = lambda *given: None
        options = argparse.Namespace(perf=False, gates=False)
        with self.dying_write(), contextlib.redirect_stdout(io.StringIO()):
            self.parity.command_run(options)
        self.assertFalse((report / "report.json").exists())

    def test_an_mbrola_row_is_never_reused(self):
        row = {"lang": "mb-en1", "args": [], "text": "a"}
        engine = self.engines()["C"]
        self.ran.write_text("")
        for _ in range(2):
            self.parity.recall_row(engine, row, "x")
        self.assertEqual(self.ran.read_text().split(), ["C", "C"])

    def test_a_record_that_is_not_text_is_not_loaded(self):
        path = Path(write(str(self.dir / "odd.jsonl"), '["a", null]\n["b", 5]\n["c", {}]\n["d", "text"]\n'))
        self.assertEqual(self.parity.Outputs(path).known, {"d": "text"})

    def test_a_crash_is_not_saved(self):
        self.compare(self.engines(C=self.build("C", end="kill -9 $$")))
        self.assertIn("C", self.compare(self.engines(C=self.build("C", end="kill -9 $$")))[1])

    def test_a_rebuilt_binary_gets_no_saved_output(self):
        self.compare(self.engines())
        self.assertIn("C", self.compare(self.engines(C=self.build("C", says="other")))[1])


class GoldenShards(unittest.TestCase):
    SIZES = {"aa": 900, "bb": 500, "cc": 400, "dd": 100, "ee": 100}

    def setUp(self):
        self.check = load("tests", "golden", "check.py")

    def shards(self, count):
        return [self.check.shard_langs(self.SIZES, index, count) for index in range(1, count + 1)]

    def test_every_language_is_in_exactly_one_shard(self):
        self.assertEqual(sorted(lang for shard in self.shards(3) for lang in shard), sorted(self.SIZES))

    def test_shards_balance_by_corpus_size(self):
        sizes = [sum(self.SIZES[lang] for lang in shard) for shard in self.shards(2)]
        self.assertEqual(sorted(sizes), [1000, 1000])

    def test_a_shard_outside_the_count_is_refused(self):
        for text in ("0/4", "5/4", "x", "1/0"):
            with self.assertRaises(ValueError, msg=text):
                self.check.parse_shard(text)
        self.assertEqual(self.check.parse_shard("2/4"), (2, 4))

    def test_one_shard_cannot_rewrite_the_ceilings(self):
        done = subprocess.run(
            [sys.executable, "-I", os.path.join(ROOT, "tests", "golden", "check.py"),
             "--shard", "1/4", "--write-ceilings"], capture_output=True, text=True, timeout=60)
        self.assertEqual(done.returncode, 2, done.stdout + done.stderr)
        self.assertIn("--write-ceilings", done.stderr)


class ParityShards(unittest.TestCase):
    def setUp(self):
        self.parity = load("tests", "parity", "parity.py")

    def options(self, shard, **given):
        return argparse.Namespace(shard=shard, langs="en", rows=5, lib_rows=3, **given)

    def keys(self, jobs):
        return [self.parity.job_key(*job) for job in jobs]

    def test_the_shards_together_run_every_row_once(self):
        for jobs in (lambda options: self.parity.jobs_for("1", options), self.parity.known_jobs_for):
            whole = self.keys(jobs(self.options(None)))
            parts = [key for index in (1, 2, 3) for key in self.keys(jobs(self.options(f"{index}/3")))]
            self.assertEqual(sorted(parts), sorted(whole))

    def test_a_bad_shard_is_a_setup_failure(self):
        for text in ("0/3", "4/3", "3", "a/b"):
            with self.assertRaises(self.parity.SetupError, msg=text):
                self.parity.shard_of([1, 2, 3], text)

    def test_a_reproduction_command_runs_from_any_checkout(self):
        options = argparse.Namespace(base="abc", new="def")
        command = self.parity.repro_command(options, {"lang": "en", "args": [], "text": "a"}, "x")
        self.assertIn("python3 -I tests/parity/parity.py one", command)

    def test_a_run_saved_without_a_shard_can_still_be_resumed(self):
        self.assertIn("shard", self.parity.SAVED)
        self.assertIsNone(self.parity.with_added_defaults({})["shard"])


class ParityNeeded(unittest.TestCase):
    def setUp(self):
        self.ci = load("tests", "parity", "ci.py")

    def test_documentation_alone_skips_the_comparison(self):
        self.assertFalse(self.ci.needs_comparison(["README.md", "docs/modules/ROOT/nav.adoc", "tests/golden/GAPS.md"]))

    def test_any_other_path_runs_it(self):
        for path in ("src/lib.rs", "Cargo.lock", "something/unheard-of", "docs.rs", "src/docs/x.rs", "a.md.rs"):
            self.assertTrue(self.ci.needs_comparison(["README.md", path]), path)

    def test_an_empty_list_runs_it(self):
        self.assertTrue(self.ci.needs_comparison([]))

    def test_the_command_reads_nul_separated_paths(self):
        script = os.path.join(ROOT, "tests", "parity", "ci.py")
        for given, wanted in ((b"README.md\0docs/a b.png\0", "false"), (b"README.md\0src/a\nb.md.rs\0", "true")):
            done = subprocess.run([sys.executable, "-I", script], input=given, capture_output=True, timeout=60)
            self.assertEqual(done.stdout.decode().strip(), wanted)


if __name__ == "__main__":
    unittest.main()
