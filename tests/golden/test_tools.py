"""Self-test: the comparison tools fail when the engine or their input fails.

    python3 -I tests/golden/test_tools.py
"""
import argparse
import contextlib
import importlib.util
import io
import os
import subprocess
import sys
import tempfile
import unittest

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


if __name__ == "__main__":
    unittest.main()
