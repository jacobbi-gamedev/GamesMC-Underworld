"""Quest format and deterministic generation checks, without a game or SDK."""
from contextlib import redirect_stderr
from io import StringIO
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts"))
import generate_quests as gen


class GeneratorTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.source = self.root / "quest"
        self.source.mkdir()
        self.output = self.root / "generated.rs"

    def quest(self, name, **updates):
        data = dict(format=1, requires=[], event="gather_fibre", count=1, reward=1)
        data.update(updates)
        path = self.source / f"{name}.json"
        path.write_text(json.dumps(data), encoding="utf-8")
        return path

    def test_samples_offer_independent_branches(self):
        data = gen.load(gen.SOURCE)
        self.assertEqual(data["underforge:reed"]["requires"], [])
        self.assertEqual(data["underforge:first_wedge"]["requires"], ["underforge:reed"])
        for branch, event in [("first_bar", "craft_bar"), ("first_strand", "weave_strand")]:
            quest = data[f"underforge:{branch}"]
            self.assertEqual(quest["requires"], ["underforge:first_wedge"])
            self.assertEqual(quest["event"], event)

    def test_forward_references_and_canonical_order(self):
        refs = ["underforge:type", "underforge:com10"]
        self.quest("a", requires=refs)
        self.quest("type", count=4294967295)
        self.quest("com10", reward=4294967295)
        result = gen.generate(self.source)
        self.assertIn('requires: &["underforge:com10", "underforge:type"]', result)
        self.assertLess(result.index('id: "underforge:a"'), result.index('id: "underforge:type"'))
        self.quest("a", requires=refs[::-1])
        self.assertEqual(gen.generate(self.source), result)
        self.quest("a", requires=refs, reward=2)
        fingerprint = lambda table: next(line for line in table.splitlines() if "FINGERPRINT" in line)
        self.assertNotEqual(fingerprint(gen.generate(self.source)), fingerprint(result))

    def test_reports_cycles_and_every_blocked_descendant(self):
        self.quest("root")
        self.quest("a", requires=["underforge:b"])
        self.quest("b", requires=["underforge:a"])
        self.quest("c", requires=["underforge:root", "underforge:b"])
        self.quest("d", requires=["underforge:d"])
        with self.assertRaisesRegex(ValueError, "cycle") as failure:
            gen.load(self.source)
        for name in "abcd":
            self.assertIn(f"{name}.json: requires: unreachable", str(failure.exception))
        self.assertNotIn("root.json", str(failure.exception))

    def test_missing_quest_and_unknown_event(self):
        self.quest("a", requires=["underforge:missing"])
        self.quest("b", event="client_says_complete")
        with self.assertRaises(ValueError) as failure:
            gen.load(self.source)
        self.assertIn("a.json: requires[0]: missing quest underforge:missing", str(failure.exception))
        self.assertIn("b.json: event: unknown event", str(failure.exception))

    def test_rejects_malformed_fields(self):
        for bad in [
            dict(format=True), dict(format=1.0), dict(format=2), dict(count=0), dict(count=1.0),
            dict(reward=-1), dict(reward=True), dict(count=4294967296), dict(reward=4294967296),
            dict(event=None), dict(event=[]), dict(requires="root"), dict(requires=[{}]),
            dict(requires=["underforge:con"]), dict(requires=["other:a"]), dict(extra=0),
            dict(requires=["underforge:root"] * 2),
        ]:
            with self.subTest(bad=bad):
                self.quest("root")
                self.quest("test", **bad)
                with self.assertRaisesRegex(ValueError, "test.json"):
                    gen.generate(self.source)

    def test_invalid_files_and_empty_catalog(self):
        with self.assertRaisesRegex(ValueError, "no definitions"):
            gen.load(self.source)
        for raw in [b"{}", b"[]", b"null", b"{", b"\xff", b'{"a":1,"a":2}']:
            with self.subTest(raw=raw):
                (self.source / "raw.json").write_bytes(raw)
                with self.assertRaisesRegex(ValueError, "raw.json"):
                    gen.load(self.source)
        for name in ["com0", "com1", "lpt9", "aux", "con", "nul", "prn", "A", "1a", "a" * 65]:
            self.assertIsNone(gen.ID.fullmatch("underforge:" + name))
        self.assertIsNotNone(gen.ID.fullmatch("underforge:" + "a" * 64))

    def test_check_does_not_create_or_change_files(self):
        self.quest("start")
        with patch.object(gen, "SOURCE", self.source), patch.object(gen, "OUTPUT", self.output), \
                redirect_stderr(StringIO()):
            self.assertEqual(gen.main(["--check"]), 1)
            self.assertFalse(self.output.exists())
            self.assertEqual(gen.main([]), 0)
            self.assertEqual(gen.main(["--check"]), 0)
            original = self.output.read_bytes()
            self.quest("start", count=2)
            self.assertEqual(gen.main(["--check"]), 1)
            self.quest("start", count=-1)
            self.assertEqual(gen.main([]), 1)
            self.assertEqual(self.output.read_bytes(), original)


if __name__ == "__main__":
    unittest.main()
