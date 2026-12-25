"""The criterion of #31: a machine is added with data and at most one behaviour function."""
import tempfile
import unittest
from pathlib import Path

import second_machine
from second_machine import ROOT

import content
import generate_quests
import progression


class SecondMachine(unittest.TestCase):
    def test_files_alone_add_a_machine_that_can_be_reached(self):
        found = content.Content(second_machine.overlaid())
        self.assertEqual([str(p) for p in found.problems], [])
        quests = generate_quests.load(generate_quests.SOURCE)
        made = progression.Progression(found, progression.DATA.read_bytes(), quests)
        self.assertEqual([str(p) for p in made.problems], [])
        self.assertIn("underforge:twister", made.reached)

    def test_only_the_generated_table_differs_in_rust(self):
        with tempfile.TemporaryDirectory() as folder:
            folder = Path(folder).resolve() / "mod"
            second_machine.stage(folder)
            changed = [source for source, target in second_machine.stage_native.FILES.items()
                       if (folder / target).read_bytes() != (ROOT / source).read_bytes()]
            self.assertEqual(changed, ["crates/content/src/generated.rs"])
            self.assertIn('id: "underforge:twister"', (folder / "src/content/generated.rs").read_text(encoding="utf-8"))
            self.assertTrue((folder / "data/underforge/horizon/menu/twister.json").is_file())


if __name__ == "__main__":
    unittest.main()
