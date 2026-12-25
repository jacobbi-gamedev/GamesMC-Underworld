"""The reachability check of docs/development/progression.md, on small made-up content and on the shipped content."""
import contextlib
import io
import itertools
import json
import random
import re
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from sample import (BLOCK, ITEM, LANG, MACHINE, MENU, POWER, RECIPE, ROOT, RULES, SOURCE, TOOL, add_block, add_item, encode,
                    recipe, write)

import content
import generate_quests
import progression
from progression import FILE

ROCK_TAG = progression.ROCK_TAG


def ours(name):
    return f"underforge:{name}"


def source(mount, gives, period=100, **fields):
    return {"format": 1, "mount": ours(mount), "gives": {"id": ours(gives)}, "work": "timed", "period": period,
            "holds": 8, "site": mount, **fields}


class Case(unittest.TestCase):
    maxDiff = None

    def setUp(self):
        """A reed in the room gives fibre, and the world has rock. Nothing else."""
        self.files = {LANG: {f"tier.underforge.{n}": f"Name {n}" for n in range(4)}}
        self.files[RULES] = {"format": 1, "cut_bare": 400, "site_radius": 4, "site_full": 2, "hum_radius": 8, "hum_time": 9,
                             "bay_reach": 6}
        self.files[ROCK_TAG] = {"values": [ours("rock")]}
        for name in ("reed", "rock"):
            add_block(self.files, name, item=False)
        add_item(self.files, "fibre")
        self.files[f"{SOURCE}/reed.json"] = {"format": 1, "mount": ours("reed"), "place": "room", "work": "stroke",
                                             "gives": {"id": ours("fibre")}, "period": 60}
        self.data = {"format": 1, "world": [ours("reed"), ours("rock")], "exceptions": {}}
        self.quests = {}

    def item(self, name, inputs=None, station="hand", file=None, **fields):
        """An item, and a recipe for it if there are inputs."""
        add_item(self.files, name)
        if inputs:
            self.make(name, inputs, station, file, **fields)

    def block(self, name, inputs=None, station="hand", **fields):
        add_block(self.files, name)
        if inputs:
            self.make(name, inputs, station, **fields)

    def make(self, name, inputs, station="hand", file=None, time=200, **fields):
        self.files[f"{RECIPE}/{file or name}.json"] = recipe(name, inputs, station, **fields) | {"time": time}

    def quest(self, name, event, *requires):
        self.quests[ours(name)] = {"event": event, "requires": [ours(r) for r in requires]}

    def run_check(self):
        made = content.Content(encode(self.files))
        self.assertEqual([str(p) for p in made.problems], [], "the test's own content is wrong")
        return progression.Progression(made, json.dumps(self.data).encode(), self.quests)

    def valid(self):
        made = self.run_check()
        self.assertEqual([str(p) for p in made.problems], [])
        return made

    def broken(self, *expected):
        """Exactly these problems, in this order: the start of each line, then parts of it."""
        lines = [str(p) for p in self.run_check().problems]
        self.assertEqual(len(lines), len(expected), lines)
        for line, (start, *parts) in zip(lines, expected):
            self.assertTrue(line.startswith(start), f"{line!r} does not start with {start!r}")
            for part in parts:
                self.assertIn(part, line)


class Reach(Case):
    def test_reachable(self):
        self.item("cloth", {"fibre": 2})
        self.item("coat", {"cloth": 2})
        self.assertLessEqual({ours("cloth"), ours("coat")}, self.valid().reached)

    def test_nothing_gives_it(self):
        self.item("ore")
        self.broken((f"{ITEM}/ore.json: underforge:ore cannot be reached", "no recipe or source gives it", FILE))

    def test_everything_behind_it_is_named_with_the_cause(self):
        self.item("ore")
        self.item("metal", {"ore": 1, "fibre": 1})
        self.broken((f"{ITEM}/metal.json: underforge:metal cannot", f"{RECIPE}/metal.json needs underforge:ore"),
                    (f"{ITEM}/ore.json: underforge:ore cannot", f"used by {RECIPE}/metal.json"))
        self.assertNotIn("fibre", str(self.run_check().problems[0]))

    def test_circle_through_a_source(self):
        """A needs B and B needs A. Content rule V10 sees only recipes, so this circle is valid content."""
        self.item("grit")
        self.block("screen", {"grit": 1})
        self.files[f"{SOURCE}/screen.json"] = source("screen", "grit")
        self.broken((f"{BLOCK}/screen.json: underforge:screen cannot", f"{RECIPE}/screen.json needs underforge:grit"),
                    (f"{ITEM}/grit.json: underforge:grit cannot",
                     f"{SOURCE}/screen.json needs underforge:screen on a cut face"))

    def test_a_way_into_the_circle(self):
        self.test_circle_through_a_source()
        self.block("rough", {"fibre": 1})
        self.files[f"{SOURCE}/rough.json"] = source("rough", "grit")
        self.valid()

    def test_a_station_that_needs_its_own_product(self):
        self.item("plate", {"fibre": 1}, ours("press"))
        self.block("press", {"plate": 1})
        self.files[f"{MACHINE}/press.json"] = {"format": 1}
        self.broken((f"{BLOCK}/press.json: underforge:press cannot", "needs underforge:plate"),
                    (f"{ITEM}/plate.json: underforge:plate cannot", "needs underforge:press in place"))

    def test_missing_station(self):
        self.item("plate", {"fibre": 1}, ours("press"))
        self.block("press")
        self.files[f"{MACHINE}/press.json"] = {"format": 1}
        self.broken((f"{BLOCK}/press.json: underforge:press cannot", f"used by {RECIPE}/plate.json", "no recipe or source"),
                    (f"{ITEM}/plate.json: underforge:plate cannot", f"{RECIPE}/plate.json needs underforge:press in place"))
        self.make("press", {"fibre": 1})
        self.valid()

    def test_fixtures_must_be_in_the_world(self):
        """`"place": "room"` is only a claim: the world list has to have the block."""
        add_block(self.files, "heel", item=False)
        self.files[f"{MACHINE}/heel.json"] = {"format": 1, "place": "room"}
        self.item("wedge", {"fibre": 1}, ours("heel"))
        self.broken((f"{BLOCK}/heel.json: underforge:heel in place cannot", "world list"),
                    (f"{ITEM}/wedge.json: underforge:wedge cannot", "needs underforge:heel in place"))
        self.data["world"].append(ours("heel"))
        self.valid()

    def test_a_block_in_the_world_is_not_an_item_in_the_pack(self):
        self.block("light")
        self.data["world"].append(ours("light"))
        self.broken((f"{BLOCK}/light.json: underforge:light cannot",))

    def test_missing_tool_station(self):
        self.item("strand", {"fibre": 1}, ours("cord"))
        self.item("cord")
        self.files[f"{TOOL}/cord.json"] = {"format": 1}
        self.broken((f"{ITEM}/cord.json: underforge:cord cannot",),
                    (f"{ITEM}/strand.json: underforge:strand cannot", "needs underforge:cord"))
        self.make("cord", {"fibre": 1})
        self.valid()

    def test_a_tool_needed_for_a_resource(self):
        self.item("tang")
        self.item("hammer")
        self.block("mesh", {"fibre": 1})
        self.files[f"{SOURCE}/mesh.json"] = source("mesh", "tang", needs=[ours("hammer")])
        self.broken((f"{ITEM}/hammer.json: underforge:hammer cannot", f"used by {SOURCE}/mesh.json"),
                    (f"{ITEM}/tang.json: underforge:tang cannot", f"{SOURCE}/mesh.json needs underforge:hammer"))
        self.make("hammer", {"fibre": 1})
        self.valid()

    def test_no_rock_to_cut(self):
        self.item("grit")
        self.block("rough", {"fibre": 1})
        self.files[f"{SOURCE}/rough.json"] = source("rough", "grit")
        self.valid()
        self.files[ROCK_TAG] = {"values": [ours("reed"), {"id": ours("rock"), "required": False}]}
        self.valid()
        add_block(self.files, "old_rock", item=False)
        self.data["world"][1] = ours("old_rock")
        self.files[ROCK_TAG] = {"values": [ours("rock")]}
        self.broken((f"{BLOCK}/rock.json: underforge:rock in place cannot",),
                    (f"{ITEM}/grit.json: underforge:grit cannot", "needs underforge:rough on a cut face"),
                    (f"{ROCK_TAG}: a cut face cannot", f"used by {SOURCE}/rough.json"))

    def test_alternatives(self):
        self.item("ore")
        self.item("metal", {"ore": 1})
        self.make("metal", {"fibre": 1}, file="metal_from_fibre")
        # One way is enough for metal. Ore is still wrong, because a recipe asks for it.
        self.broken((f"{ITEM}/ore.json: underforge:ore cannot", f"used by {RECIPE}/metal.json"))
        self.make("metal", {"ore": 2}, file="metal_from_fibre")
        self.broken((f"{ITEM}/metal.json", f"{RECIPE}/metal.json needs", f"{RECIPE}/metal_from_fibre.json needs"),
                    (f"{ITEM}/ore.json",))

    def test_built_at_the_anchor(self):
        add_block(self.files, "brace", item=False)
        self.broken((f"{BLOCK}/brace.json: underforge:brace in place cannot",))
        self.make("brace", {"fibre": 4}, "anchor")
        self.valid()

    def test_power(self):
        """It takes a block that makes power and one that holds it, both within reach."""
        self.block("mill", {"fibre": 1})
        self.files[f"{BLOCK}/mill.json"]["menu"] = ours("mill")
        self.files[f"{MENU}/mill.json"] = {"slots": 2, "inputs": [0], "results": [1]}
        machine = self.files[f"{MACHINE}/mill.json"] = {"format": 1, "slots": {"input": 1, "output": 1}}
        self.item("flour", {"fibre": 1}, ours("mill"))
        self.valid()
        machine |= {"energy": {"capacity": 20, "per_tick": 1}, "sides": {"back": "energy"}}
        self.files[f"{MENU}/mill.json"]["data_slots"] = 4
        self.broken((f"{ITEM}/flour.json: underforge:flour cannot", "needs power"),
                    (f"{RECIPE}/flour.json: power cannot", "nothing makes and holds power"))
        self.block("wheel", {"fibre": 1})
        self.files[f"{POWER}/wheel.json"] = {"format": 1, "work": "make", "per_tick": 1}
        self.block("wire", {"fibre": 1})
        self.files[f"{POWER}/wire.json"] = {"format": 1, "work": "carry"}
        self.broken((f"{ITEM}/flour.json: underforge:flour cannot", "needs power"),
                    (f"{RECIPE}/flour.json: power cannot", "nothing makes and holds power"))
        self.block("cell", {"spark": 1})
        self.files[f"{POWER}/cell.json"] = {"format": 1, "work": "hold", "capacity": 5}
        self.item("spark")
        problems = [str(p) for p in self.run_check().problems]
        self.assertTrue(any("power cannot" in p and "needs underforge:cell in place" in p for p in problems), problems)
        self.make("spark", {"fibre": 1})
        steps = [step.way.do for step in self.valid().shortest(ours("flour"))[1]]
        self.assertIn("join underforge:wheel and underforge:cell", steps)
        for source, storage in (("dew", "power"), ("power", "brine"), ("dew", "dew")):
            self.files[f"{POWER}/wheel.json"]["medium"] = source
            self.files[f"{POWER}/cell.json"]["medium"] = storage
            self.broken((f"{ITEM}/flour.json: underforge:flour cannot", "needs power"),
                        (f"{RECIPE}/flour.json: power cannot", "nothing makes and holds power"))


class Quests(Case):
    def test_reachable(self):
        self.quest("start", "gather_fibre")
        self.assertEqual(self.valid().completed(), {ours("start")})

    def test_item_that_does_not_exist(self):
        self.quest("bar", "craft_bar")
        self.broken(("definitions/quest/bar.json: underforge:bar cannot", "no recipe or source gives it"))

    def test_item_out_of_reach(self):
        self.item("tang")
        self.item("bar", {"tang": 1})
        self.quest("first_bar", "craft_bar")
        self.broken((f"{ITEM}/bar.json: underforge:bar cannot", "used by definitions/quest/first_bar.json",
                     "needs underforge:tang"), (f"{ITEM}/tang.json",))

    def test_quests_behind_an_exception_are_listed(self):
        self.data["exceptions"][ours("bar")] = "Later."
        self.quest("start", "gather_fibre")
        self.quest("bar", "craft_bar", "start")
        self.quest("after", "gather_fibre", "bar")
        made = self.valid()
        self.assertEqual(made.completed(), {ours("start")})
        self.assertIn("- quest after: cannot be completed.\n- quest bar: cannot be completed.", made.report())

    def test_every_event_names_an_item(self):
        for event, id in generate_quests.EVENTS.items():
            self.assertRegex(id, generate_quests.ID, event)


class Exceptions(Case):
    def test_excused(self):
        self.item("nap")
        self.data["exceptions"][ours("nap")] = "The bed comes later."
        self.assertIn("- nap: The bed comes later. Used by: nothing.", self.valid().report())

    def test_does_not_spread(self):
        self.item("nap")
        self.item("bread", {"nap": 1})
        self.data["exceptions"][ours("nap")] = "The bed comes later."
        self.broken((f"{ITEM}/bread.json: underforge:bread cannot", "needs underforge:nap"))

    def test_block_without_an_item(self):
        add_block(self.files, "brace", item=False)
        self.data["exceptions"][ours("brace")] = "Later."
        self.valid()
        self.make("brace", {"fibre": 4}, "anchor")
        self.broken((f'{FILE}: exceptions["underforge:brace"]: outdated: it can be reached now',))

    def test_outdated(self):
        self.data["exceptions"] = {ours("fibre"): "Why?", ours("ghost"): "Gone."}
        self.broken((f'{FILE}: exceptions["underforge:fibre"]: outdated: it can be reached now',),
                    (f'{FILE}: exceptions["underforge:ghost"]: outdated: nothing defines or uses it',))

    def test_reason_and_id(self):
        self.item("nap")
        for reason in ("", " ", None, 1):
            with self.subTest(reason):
                self.data["exceptions"] = {ours("nap"): reason}
                self.broken((f'{FILE}: exceptions["underforge:nap"]: a reason is needed',))
        self.data["exceptions"] = {"nap": "Later."}
        self.broken((f"{ITEM}/nap.json",), (f"{FILE}: exceptions.nap: ", "not an id"))


class DataFile(Case):
    def test_world(self):
        self.data["world"] += [ours("ghost"), ours("reed"), "rock"]
        self.broken((f"{FILE}: world[2]: no block underforge:ghost",), (f"{FILE}: world[3]: ", "twice"),
                    (f"{FILE}: world[4]: ", "not an id"))

    def test_strict(self):
        self.data["wrold"] = []
        self.broken((f"{FILE}: wrold: unknown field",))
        made = content.Content(encode(self.files))
        for data, text in ((b"{", "not JSON"), (b"[]", "not a JSON object"), (b'{"format": 2}', "not supported"),
                           (b'{"format": 1}', "missing"), (b'{"format": 1, "format": 1}', "repeated key")):
            with self.subTest(data):
                made.problems.clear()
                problems = progression.Progression(made, data, {}).problems
                self.assertTrue(any(p.file == FILE and text in p.text for p in problems), problems)


class Shortest(Case):
    def path(self, name):
        made = self.valid()
        ticks, steps = made.shortest(ours(name))
        return ticks, [(progression.short(way.do), times) for way, times in steps if way.do != "find"]

    def add_grit(self):
        self.item("grit")
        self.block("rough", {"fibre": 16}, time=200, tier=0)
        self.files[f"{SOURCE}/rough.json"] = source("rough", "grit", 1200)

    def test_spent_things_are_multiplied_and_kept_things_are_not(self):
        self.add_grit()
        self.item("lamp", {"grit": 6, "fibre": 1})
        # 17 fibre, one screen, one cut by hand, six periods, the lamp
        self.assertEqual(self.path("lamp"), (17 * 60 + 200 + 400 + 6 * 1200 + 200, [
            ("stroke reed", 17), ("make in hand", 1), ("cut with an empty hand", 1), ("hang", 1), ("wait for rough", 6),
            ("make in hand", 1)]))

    def test_whole_batches(self):
        self.item("step", {"fibre": 1}, count=2)
        self.item("stair", {"step": 3})
        self.assertEqual(self.path("stair"), (2 * 60 + 2 * 200 + 200, [
            ("stroke reed", 2), ("make in hand", 2), ("make in hand", 1)]))

    def test_a_tool_is_used_when_it_pays(self):
        self.add_grit()
        self.item("wedge", {"fibre": 3}, time=80)
        self.files[f"{TOOL}/wedge.json"] = {"format": 1, "cut_ticks": 80}
        ticks, steps = self.path("grit")
        self.assertEqual(ticks, 19 * 60 + 200 + 80 + 80 + 1200)
        self.assertIn(("cut with wedge", 1), steps)
        self.files[f"{TOOL}/wedge.json"]["cut_ticks"] = 141  # 260 for the wedge itself, so now one more than by hand
        ticks, steps = self.path("grit")
        self.assertEqual(ticks, 16 * 60 + 200 + 400 + 1200)
        self.assertIn(("cut with an empty hand", 1), steps)

    def test_distance_costs_cuts(self):
        self.add_grit()
        self.files[f"{SOURCE}/rough.json"]["min_distance"] = 5
        self.assertIn(("cut with an empty hand", 5), self.path("grit")[1])

    def test_the_shorter_alternative_depends_on_the_amount(self):
        self.item("press", {"fibre": 10})
        self.files[f"{TOOL}/press.json"] = {"format": 1}
        self.item("felt", {"fibre": 5}, file="slow")
        self.make("felt", {"fibre": 1}, ours("press"), file="fast")
        self.item("one", {"felt": 1})
        self.item("ten", {"felt": 10})
        self.assertEqual(self.path("one")[0], 5 * 60 + 200 + 200)
        self.assertEqual(self.path("ten")[0], 10 * 60 + 200 + 10 * 260 + 200)

    def test_the_first_one_cannot_come_from_itself(self):
        """The good screen is much faster, but its own grit has to come from the rough one."""
        self.add_grit()
        self.block("screen", {"grit": 2}, time=20)
        self.files[f"{SOURCE}/screen.json"] = source("screen", "grit", 2)
        self.assertEqual(self.path("screen")[0], 16 * 60 + 200 + 400 + 2 * 1200 + 20)
        self.assertEqual(self.path("grit")[0], 16 * 60 + 200 + 400 + 1200)

    def test_agrees_with_trying_everything(self):
        """Random content with many alternatives, against every choice of ways."""
        roll = random.Random(32)
        for number in range(60):
            self.setUp()
            names = ["fibre"]
            for n in range(6):
                name = f"i{n}"
                self.item(name)
                for way in range(roll.choice((1, 2, 2, 3))):
                    inputs = {i: roll.randint(1, 4) for i in roll.sample(names, min(len(names), roll.randint(1, 2)))}
                    tools = [i for i in names if i not in inputs and i != "fibre"]
                    station = ours(roll.choice(tools)) if tools and roll.random() < 0.5 else "hand"
                    if station != "hand":
                        self.files[f"{TOOL}/{station[11:]}.json"] = {"format": 1}
                    self.make(name, inputs, station, f"{name}_{way}", roll.randint(1, 500), count=roll.randint(1, 3))
                names.append(name)
            made = self.valid()
            for name in names:
                plans = [made.plan(ours(name), dict(zip(made.ways, ways)))
                         for ways in itertools.product(*made.ways.values())]
                best = min(plan[0] for plan in plans if plan)
                self.assertEqual(made.shortest(ours(name))[0], best, (number, name))


class Report(Case):
    def test_tiers(self):
        self.item("cloth", {"fibre": 1})
        self.item("coat", {"cloth": 3})
        self.item("crown", {"coat": 1}, tier=3)
        text = self.valid().report()
        parts = re.split(r"\n## ", text)
        self.assertEqual([p.partition("\n")[0] for p in parts[1:]], [
            "Tier 0: Name 0", "Tier 1: Name 1", "Tier 2: Name 2", "Tier 3: Name 3", "Everything that can be made",
            "Out of reach for now"])
        self.assertIn("Shortest path: fibre, 3 s.", parts[1])
        self.assertIn("Shortest path: cloth, 13 s.", parts[2])
        self.assertIn("Nothing of this tier can be reached yet.", parts[3])
        self.assertIn("Shortest path: crown, 59 s.", parts[4])
        self.assertIn("| cloth | 1 | 13 |\n| coat | 1 | 49 |\n| crown | 3 | 59 |", parts[5])
        self.assertIn("Nothing.", parts[6])

    def test_lowest_tier_counts(self):
        self.item("cloth", {"fibre": 1}, tier=2)
        self.make("cloth", {"fibre": 9}, file="other", tier=1)
        self.assertIn("| cloth | 1 | 13 |", self.valid().report())

    def test_order_of_files_does_not_matter(self):
        self.item("a", {"fibre": 1})
        self.make("a", {"fibre": 1}, file="z")
        self.block("b", {"a": 2})
        self.files[f"{SOURCE}/b.json"] = source("b", "a")
        self.item("lost")
        self.data["exceptions"] = {ours("lost"): "x", ours("bar"): "y"}
        self.quest("one", "craft_bar")
        self.quest("two", "craft_bar")
        text = self.valid().report()
        self.files = dict(reversed(self.files.items()))
        self.quests = dict(reversed(self.quests.items()))
        self.data["world"].reverse()
        self.data["exceptions"] = dict(reversed(self.data["exceptions"].items()))
        self.assertEqual(self.valid().report(), text)


class Command(Case):
    def main(self):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            return progression.main(), out.getvalue(), err.getvalue()

    def test_shipped_content(self):
        code, out, err = self.main()
        self.assertEqual((code, err), (0, ""))
        self.assertTrue(out.isascii())
        self.assertIn("## Tier 1", out)

    def test_exit_codes(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name)
        data, quests = root / "progression.json", root / "definitions/quest"
        data.write_text(json.dumps(self.data), encoding="utf-8")
        write(root, self.files)
        with mock.patch.object(content, "CONTENT", root), mock.patch.object(progression, "DATA", data), \
                mock.patch.object(generate_quests, "SOURCE", quests):
            self.assertEqual(self.main()[0], 1, "no quests")
            quest = {"format": 1, "requires": [], "event": "gather_fibre", "count": 1, "reward": 1}
            write(root, {"definitions/quest/start.json": quest})
            self.assertEqual(self.main()[0], 0)
            write(root, {"definitions/quest/start.json": quest | {"event": "craft_bar"}})
            code, out, err = self.main()
            self.assertEqual((code, out), (1, ""))
            self.assertIn("definitions/quest/start.json: underforge:bar cannot be reached", err)
            write(root, {"definitions/quest/start.json": quest, f"{RECIPE}/bad.json": {}})
            code, _, err = self.main()
            self.assertEqual(code, 1)
            self.assertIn("fix the content first", err)

    def test_world_list_is_what_the_generator_places(self):
        """A block in the list that the native mod never asks for would hide that something cannot be reached."""
        adapter = (ROOT / "mods/underforge/src/start.rs").read_text(encoding="utf-8")
        placed = re.findall(r'block_key\("(underforge:\w+)"\)', adapter)
        self.assertLessEqual(set(json.loads(progression.DATA.read_text(encoding="utf-8"))["world"]), set(placed))


if __name__ == "__main__":
    unittest.main()
