"""Self-test of the rules that guard the ceilings files.

    python3 -I tests/golden/test_ratchet.py
"""
import contextlib
import importlib.util
import io
import json
import os
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "parity"))

import parity  # noqa: E402
import ratchet  # noqa: E402


def lint_check():
    spec = importlib.util.spec_from_file_location("lint_check", os.path.join(HERE, "..", "lint", "check.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def quietly(function, *args, **kwargs):
    with contextlib.redirect_stdout(io.StringIO()):
        return function(*args, **kwargs)


class Ceilings(unittest.TestCase):
    def setUp(self):
        self.scratch = tempfile.TemporaryDirectory()
        self.addCleanup(self.scratch.cleanup)
        self.path = os.path.join(self.scratch.name, "ceilings.json")

    def stored(self):
        with open(self.path, encoding="utf-8") as f:
            return json.load(f)

    def store(self, value):
        with open(self.path, "w", encoding="utf-8") as f:
            json.dump(value, f)


class Rewrite(Ceilings):
    def test_a_raised_count_is_refused_and_the_file_kept(self):
        self.store({"en": 2})
        self.assertEqual(quietly(ratchet.write_ceilings, self.path, {"en": 3}, allow_raise=False), 1)
        self.assertEqual(self.stored(), {"en": 2})

    def test_a_raised_nested_count_is_refused(self):
        self.store({"en": {"wav": 2, "events": 1}})
        measured = {"en": {"wav": 2, "events": 2}}
        self.assertEqual(quietly(ratchet.write_ceilings, self.path, measured, allow_raise=False), 1)

    def test_the_override_writes_a_raised_count(self):
        self.store({"en": 2})
        self.assertEqual(quietly(ratchet.write_ceilings, self.path, {"en": 3}, allow_raise=True), 0)
        self.assertEqual(self.stored(), {"en": 3})

    def test_lower_and_new_counts_are_written(self):
        self.store({"en": 2})
        self.assertEqual(quietly(ratchet.write_ceilings, self.path, {"en": 1, "de": 9}, allow_raise=False), 0)
        self.assertEqual(self.stored(), {"de": 9, "en": 1})

    def test_a_missing_file_is_created(self):
        self.assertEqual(quietly(ratchet.write_ceilings, self.path, {"en": 1}, allow_raise=False), 0)
        self.assertEqual(self.stored(), {"en": 1})


class Lint(Ceilings):
    def test_a_raised_lint_count_is_refused_and_the_file_kept(self):
        lint = lint_check()
        self.store({"clippy::unwrap_used": 1})
        self.assertEqual(quietly(lint.write_ceilings, self.path, {"clippy::unwrap_used": 2}), 1)
        self.assertEqual(self.stored(), {"clippy::unwrap_used": 1})

    def test_a_deleted_lint_ceiling_fails(self):
        lint = lint_check()
        self.assertEqual(lint.missing({"clippy::unwrap_used": 1}), ["clippy::indexing_slicing"])


class ParityGate(unittest.TestCase):
    def test_a_deleted_ceiling_key_is_reported(self):
        self.assertEqual(parity.raised({"en": 1, "de": 2}, {"en": 1}, "golden"), ["golden/de: removed"])

    def test_a_deleted_nested_key_is_reported(self):
        old, new = {"en": {"wav": 1, "events": 1}}, {"en": {"wav": 1}}
        self.assertEqual(parity.raised(old, new, "wav"), ["wav/en/events: removed"])


if __name__ == "__main__":
    unittest.main()
