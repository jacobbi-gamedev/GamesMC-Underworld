"""The shipped chain can be made from nothing, and the shared recipe files are judged as in the game."""
import unittest
from pathlib import Path

import sample  # noqa: F401, puts scripts/ on the path

import content

RECIPES = Path(__file__).resolve().parent / "recipes"
PROBE = "data/underforge/recipe/probe.json"


class Chain(unittest.TestCase):
    def setUp(self):
        self.content = content.Content(content.read_files(content.CONTENT))
        self.assertEqual([str(p) for p in self.content.problems], [])

    def reach(self):
        """What a player can have who starts with nothing in a room with its fixtures."""
        have, changed = set(), True
        stations = {id for id, m in self.content.machine.items() if m["place"] == "room"} | {"hand", "anchor"}
        while changed:
            changed = False
            made = [s["gives"].id for s in self.content.source.values()
                    if (s["place"] == "room" or s["mount"] in have) and all(id in have for _, id in s["needs"])]
            made += [r["result"].id for r in self.content.recipe.values()
                     if r["station"] in stations | have and all(s.id in have for s in r["inputs"])]
            for id in made:
                if id not in have:
                    have.add(id)
                    changed = True
        return have

    def test_everything_in_the_chain_comes_from_an_empty_inventory(self):
        have = self.reach()
        for id in ("fibre", "wedge", "rough_screen", "grit", "light", "screen", "brace", "treadle", "shoe", "cord"):
            self.assertIn(f"underforge:{id}", have)
        for id, recipe in self.content.recipe.items():
            self.assertIn(recipe["result"].id, have, id)
        for id, source in self.content.source.items():
            self.assertIn(source["gives"].id, have, id)

    def test_nothing_but_fibre_is_needed_to_start_again(self):
        """Losing everything must not end the game, so the first tool and screen need only what the reed gives."""
        reed = self.content.source["underforge:reed"]["gives"].id
        for id in ("wedge", "rough_screen"):
            self.assertEqual([s.id for s in self.content.recipe[f"underforge:{id}"]["inputs"]], [reed], id)


class SharedRecipes(unittest.TestCase):
    """tests/native/chain.rs reads the same files with the game's rules."""

    def problems(self, path):
        files = content.read_files(content.CONTENT)
        # Only the probe, so that rules between recipes cannot hide or cause an answer.
        files = {f: data for f, data in files.items() if not f.startswith("data/underforge/recipe/")}
        files[PROBE] = path.read_bytes()
        found = content.Content(files).problems
        return [str(p) for p in found if p.file == PROBE]

    def test_good(self):
        paths = sorted((RECIPES / "good").glob("*.json"))
        self.assertTrue(paths)
        for path in paths:
            with self.subTest(path.name):
                self.assertEqual(self.problems(path), [])

    def test_bad(self):
        paths = sorted((RECIPES / "bad").glob("*.json"))
        self.assertTrue(paths)
        for path in paths:
            with self.subTest(path.name):
                self.assertNotEqual(self.problems(path), [])


if __name__ == "__main__":
    unittest.main()
