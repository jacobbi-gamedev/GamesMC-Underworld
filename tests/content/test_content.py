"""Rules V1 to V17 of docs/api/content-format.md, the generated text and the command line."""
import contextlib
import io
import json
import re
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from sample import (ASSETS, BLOCK, ITEM, LANG, LOOT, MACHINE, MENU, POWER, RECIPE, RULES, SOURCE, TOOL, add_block,
                    add_item, encode, page_examples, recipe, sample, write)

import art_samples
import content
import content_art

SCREEN, MESH, REED, BENCH = f"{SOURCE}/screen.json", f"{RECIPE}/close_mesh.json", f"{SOURCE}/reed.json", f"{MACHINE}/bench.json"


class Case(unittest.TestCase):
    maxDiff = None

    def setUp(self):
        self.files = sample()

    def check(self):
        return content.Content(encode(self.files))

    def valid(self):
        self.assertEqual([str(p) for p in self.check().problems], [])

    def broken(self, *expected):
        """The files give exactly these problems, each (rule, file, field) and optionally a part of the message."""
        problems = self.check().problems
        self.assertEqual(sorted(p[:3] for p in problems), sorted(e[:3] for e in expected), [str(p) for p in problems])
        for rule, file, field, *text in expected:
            for part in text:
                self.assertTrue(any(p[:3] == (rule, file, field) and part in p.text for p in problems),
                                f"{part!r} is not in {[str(p) for p in problems]}")

    def each(self, file, field, rule, values, valid=()):
        """Sets a field such as `inputs[0].count` to each value in turn, then restores it."""
        *way, last = [int(p) if p.isdigit() else p for p in re.findall(r"\w+", field)]
        target = self.files[file]
        for step in way:
            target = target[step]
        before = target[last] if isinstance(target, list) else target.get(last, KeyError)
        for value in values:
            with self.subTest(field, value=value):
                target[last] = value
                self.broken((rule, file, field))
        for value in valid:
            with self.subTest(field, value=value):
                target[last] = value
                self.valid()
        if before is KeyError:
            del target[last]
        else:
            target[last] = before


class V01Json(Case):
    def test_valid(self):
        self.valid()
        self.files[f"{RECIPE}/light.json"] = json.dumps(self.files[f"{RECIPE}/light.json"], indent=4).encode() + b"\r\n"
        self.files[LANG]["other"] = "Zażółć \U0001f600"
        self.valid()

    def test_not_one_object(self):
        deep = b'{"a":' + b"[" * 100_000 + b"]" * 100_000 + b"}"
        for data, text in [(b"", "line 1"), (b"[]", "not a JSON object"), (b"1", "not a JSON object"),
                           (b"{} {}", "line 1 column 4"), (b"{", "line 1"), (b'{"a": 1,}', "line 1"),
                           (b'{\n// no\n}', "line 2"), (b"\xef\xbb\xbf{}", "byte order mark"),
                           (b'{"a": "\xff"}', "not UTF-8 at byte 7"), ('{"a": 1}'.encode("utf-16"), "not UTF-8"),
                           (b'{"a": NaN}', "NaN"), (b'{"a": -Infinity}', "Infinity"), (deep, "nested")]:
            with self.subTest(data[:20]):
                self.files[SCREEN] = data
                self.broken(("V1", SCREEN, "", text))

    def test_brackets_in_text_are_not_depth(self):
        self.files[LANG]["other"] = '\\"' + "[" * 500
        self.valid()

    def test_repeated_key(self):
        self.files[SCREEN] = json.dumps(self.files[SCREEN]).replace('"count": 1', '"count": 1, "count": 1').encode()
        self.broken(("V1", SCREEN, "gives.count", "repeated"))

    def test_every_kind_of_file(self):
        for file in (f"{LOOT}/light.json", LANG, f"{ASSETS}/models/item/nap.json", "data/minecraft/tags/item/x.json"):
            with self.subTest(file):
                self.files = sample()
                self.files[file] = b"{"
                self.broken(("V1", file, ""))

    def test_half_a_surrogate_pair(self):
        self.files[LANG] = json.dumps(self.files[LANG] | {"other": "\ud800"}).encode()
        self.broken(("V1", LANG, "other"))


class V02Format(Case):
    def test_missing_or_other(self):
        for file in (SCREEN, MESH, BENCH, f"{TOOL}/wedge.json", RULES):
            for change, text in ((None, "supported format is 1"), (2, "2 is not supported; the supported format is 1")):
                with self.subTest(file, format=change):
                    self.files = sample()
                    self.files[file]["format"] = change
                    if change is None:
                        del self.files[file]["format"]
                    self.broken(("V2", file, "format", text))

    def test_only_integer_one(self):
        self.each(SCREEN, "format", "V3", [1.0, True, "1", None], [1])

    def test_other_format_is_not_read_as_format_1(self):
        self.files[SCREEN] = {"format": 2, "new_field": 1}
        self.broken(("V2", SCREEN, "format"))


class V03Fields(Case):
    def test_missing_and_unknown(self):
        for file, required in [(SCREEN, "mount gives work period holds site"), (MESH, "type station tier inputs result time"),
                               (RULES, "cut_bare site_radius site_full hum_radius hum_time bay_reach"),
                               (f"{ITEM}/nap.json", "template max_stack_size"), (f"{BLOCK}/light.json", "template"),
                               (f"{MENU}/bench.json", "slots"), (f"{POWER}/catch.json", "work per_tick"),
                               (f"{POWER}/tie.json", "work"), (f"{POWER}/coil.json", "work capacity")]:
            for name in required.split():
                with self.subTest(file, name=name):
                    self.files = sample()
                    del self.files[file][name]
                    self.files[file]["odd name"] = 1
                    problems = [p[:3] for p in self.check().problems]
                    self.assertIn(("V3", file, name), problems)
                    self.assertIn(("V3", file, '["odd name"]'), problems)

    def test_nested_missing_and_unknown(self):
        self.files[SCREEN]["loud_period"] = {"num": 1, "dem": 2}
        self.files[SCREEN]["gives"] = {"count": 1}
        self.files[BENCH]["slots"] = {"input": 3}
        self.files[f"{BLOCK}/light.json"]["properties"]["lihgt"] = 1
        self.broken(("V3", SCREEN, "loud_period.den"), ("V3", SCREEN, "loud_period.dem"), ("V3", SCREEN, "gives.id"),
                    ("V3", BENCH, "slots.output"), ("V3", f"{BLOCK}/light.json", "properties.lihgt"))

    def test_power(self):
        catch, tie, coil = (f"{POWER}/{name}.json" for name in ("catch", "tie", "coil"))
        self.each(catch, "per_tick", "V3", [0, 1000001, 2.0, "2"], [1, 1000000])
        self.each(coil, "capacity", "V3", [0, 2147483648, 2.0], [1, 2147483647])
        self.each(tie, "work", "V3", ["take", 1, []], ["carry"])
        self.each(tie, "medium", "V3", ["", "water", 1, []], ["power", "dew", "brine"])
        self.files[catch]["capacity"] = 5
        self.files[tie]["per_tick"] = 1
        self.broken(("V3", catch, "capacity", "not allowed with make"), ("V3", tie, "per_tick", "not allowed with carry"))

    def test_integers(self):
        self.each(MESH, "inputs[1].count", "V3", [0, 100, 120, -1, 2.0, True, "2", None, [], 10 ** 200], [1, 64])
        self.each(MESH, "time", "V3", [0, 72001, 2.0, False], [1, 72000])
        self.each(MESH, "tier", "V3", [-1, 4, 2.0], [2, 3])
        self.each(SCREEN, "period", "V3", [0, 1728001, 600.0], [1728000])
        self.each(SCREEN, "holds", "V3", [0, 1025], [1, 1024])
        self.each(SCREEN, "min_distance", "V3", [-1, 1025], [0, 1024])
        self.each(SCREEN, "loud_period.num", "V3", [0, 101], [100])
        self.each(f"{TOOL}/wedge.json", "cut_ticks", "V3", [0, 72001], [1, 72000])
        self.each(f"{ITEM}/nap.json", "max_stack_size", "V3", [0, 100, 64.0], [2, 99])
        for name, high in (("cut_bare", 72000), ("site_radius", 64), ("hum_radius", 64), ("hum_time", 72000), ("bay_reach", 64)):
            self.each(RULES, name, "V3", [0, high + 1], [1, high])
        self.each(RULES, "site_full", "V3", [0, 17], [1])

    def test_bay_tools(self):
        shoe, cord = f"{TOOL}/shoe.json", f"{TOOL}/cord.json"
        self.each(shoe, "bay.line", "V3", ["column", None, 1], ["strip", "row"])
        self.each(shoe, "bay.ticks", "V3", [0, 72001, 2.0], [1, 72000])
        self.each(cord, "bay.beats", "V3", [-1, 7], [0, 6])
        self.each(cord, "charge.gain", "V3", [0, 7], [1, 6])
        self.each(cord, "charge.holds", "V3", [0, 65], [3, 64])
        self.each(cord, "charge.ticks", "V3", [0, 72001], [1, 72000])
        self.files[shoe]["bay"] = {"line": "row", "block": "underforge:none", "ticks": 1}
        self.files[cord]["bay"]["ticks"] = 5
        self.broken(("V3", cord, "bay.ticks", "needs block"), ("V6", shoe, "bay.block", "no block"))
        self.files[shoe]["bay"] = {"line": "row", "block": "underforge:treadle", "beats": 1, "odd": 1}
        self.files[cord] = {"format": 1, "bay": {}}
        self.broken(("V3", cord, "bay.line", "missing"), ("V3", shoe, "bay.ticks", "missing"),
                    ("V3", shoe, "bay.beats", "not between 0 and 0"), ("V3", shoe, "bay.odd", "unknown"))

    def test_message(self):
        self.files[MESH]["inputs"][1]["count"] = 120
        self.assertEqual([str(p) for p in self.check().problems],
                         ["data/underforge/recipe/close_mesh.json: inputs[1].count: 120 is not between 1 and 99"])

    def test_number_longer_than_python_converts(self):
        text = json.dumps(self.files[MESH])
        for sign in ("", "-"):
            self.files[MESH] = text.replace('"time": 200', f'"time": {sign}{"9" * 5000}').encode()
            self.broken(("V3", MESH, "time", "a number of 100 digits or more is not between 1 and 72000"))

    def test_number_beyond_float(self):
        self.files[f"{BLOCK}/light.json"] = b'{"template": "minecraft:stone", "properties": {"hardness": 1e999}}'
        self.broken(("V3", f"{BLOCK}/light.json", "properties.hardness"))

    def test_words_and_types(self):
        self.each(SCREEN, "work", "V3", ["times", 1, None])
        self.each(SCREEN, "place", "V3", ["wall", ["face"]], ["face"])
        self.each(SCREEN, "hum", "V3", ["quiet", {}], ["any", "loud", "still"])
        self.each(SCREEN, "site", "V3", ["", "Screen", "a-b", "9", "a\n", 1], ["type", "con"])
        self.each(SCREEN, "gives", "V3", ["underforge:grit", None, []])
        self.each(SCREEN, "needs", "V3", ["underforge:grit", {}], [[]])
        self.each(BENCH, "place", "V3", ["face", "hall"])
        self.each(MESH, "inputs", "V3", [[], [{"id": "underforge:grit"}] * 10, {}])
        self.each(MESH, "inputs[0]", "V3", ["underforge:grit", None])
        self.each(MESH, "type", "V3", [None, 1])

    def test_each_input_and_need_once(self):
        self.files[MESH]["inputs"][2]["id"] = "underforge:fibre"
        self.files[SCREEN]["needs"] = ["underforge:grit", "underforge:grit"]
        self.broken(("V3", MESH, "inputs[2].id"), ("V3", SCREEN, "needs[1]"))

    def test_stroke_has_no_store(self):
        self.files[REED] |= {"holds": 4, "site": "reed"}
        self.broken(("V3", REED, "holds"), ("V3", REED, "site"))

    def test_machine(self):
        self.files[BENCH] |= {"energy": {"capacity": 100, "per_tick": 5}, "sides": {"top": "input", "back": "energy"}}
        self.files[f"{MENU}/bench.json"]["data_slots"] = 4
        self.valid()
        # Power comes every 20 ticks, so there must be room for as long.
        self.each(BENCH, "energy.per_tick", "V3", [0, 6], [1, 5])
        self.each(BENCH, "energy.capacity", "V3", [2147483648], [2147483647])
        self.each(BENCH, "sides.top", "V3", ["in", 1], ["output", "none"])
        self.each(BENCH, "slots.input", "V3", [0, 10])
        self.files[BENCH]["sides"]["back"] = "none"
        self.broken(("V3", BENCH, "sides", "needs a side"))
        self.files[BENCH]["sides"]["back"] = "energy"
        self.each(BENCH, "behaviour", "V3", [1, None])

    def test_energy_and_sides_need_slots(self):
        self.files[f"{MACHINE}/heel.json"] |= {"energy": {"capacity": 20, "per_tick": 1}, "sides": {"back": "energy"}}
        self.broken(("V3", f"{MACHINE}/heel.json", "energy"), ("V3", f"{MACHINE}/heel.json", "sides"))

    def test_block(self):
        light = f"{BLOCK}/light.json"
        self.each(light, "properties.light", "V3", [16, -1, 12.0], [0, 15])
        self.each(light, "properties.hardness", "V3", [-0.5, "1", True], [-1, 0, 2.5])
        self.each(light, "properties.occludes", "V3", [0, "no"], [True])
        self.each(light, "template", "V3", ["stone", "underforge:bench", 1], ["minecraft:dirt"])
        self.each(light, "item", "V3", [0, None], [True])
        self.each(light, "shapes.default[0]", "V3", [[0, 0, 0, 1, 1], [1, 0, 0, 0, 1, 1], "box", [0, 0, 0, 1, 1, True]],
                  [[0, 0, 0, 1, 1, 1]])
        self.each(light, "shapes", "V3", [[]], [{"property": "lit", "values": {"true": []}}])
        self.files[light]["shapes"] = {"property": "lit", "values": {"true": [[1, 0, 0, 0, 0, 0]]}}
        self.broken(("V3", light, "shapes.values.true[0]"))
        self.files[light]["shapes"] = {}
        self.broken(("V3", light, "shapes.default"))

    def test_block_without_item_has_no_components(self):
        self.files[f"{BLOCK}/brace.json"]["components"] = {"minecraft:food": {}}
        self.broken(("V3", f"{BLOCK}/brace.json", "components"))

    def test_item(self):
        nap = f"{ITEM}/nap.json"
        self.each(nap, "rarity", "V3", ["legendary", 1], ["epic"])
        self.files[nap]["components"] = {"!minecraft:food": {}, "other:thing": 1}
        self.valid()
        self.files[nap]["components"] = {"food": {}, "!minecraft:food": 1, "minecraft:max_stack_size": 5}
        self.broken(("V3", nap, "components.food"), ("V3", nap, 'components["!minecraft:food"]'),
                    ("V3", nap, 'components["minecraft:max_stack_size"]'))

    def test_old_loot_condition(self):
        pool = self.files[f"{LOOT}/light.json"]["pools"][0]
        survives = {"type": "minecraft:survives_explosion"}
        pool["condition"] = pool["entries"][0]["condition"] = survives
        self.valid()
        pool["conditions"] = pool["entries"][0]["conditions"] = [survives]
        self.broken(("V3", f"{LOOT}/light.json", "pools[0].conditions", "since 26.4 it is condition"),
                    ("V3", f"{LOOT}/light.json", "pools[0].entries[0].conditions"))

    def test_menu(self):
        menu = f"{MENU}/bench.json"
        self.files[menu]["inputs"] = [0, 1, 4]
        self.broken(("V3", menu, "inputs[2]"))
        self.files[menu] |= {"inputs": [0, 1, 2], "results": [2]}
        self.broken(("V3", menu, "results[0]", "twice"), ("V15", menu, "results"))

    def test_rules_may_be_absent_only_without_definitions(self):
        del self.files[RULES]
        self.broken(("V3", RULES, "", "missing"))
        self.files = {"definitions/quest/reed.json": {}, "data/minecraft/tags/item/x.json": {}}
        self.valid()

    def test_file_that_nothing_reads(self):
        files = ["definitions/sources/screen.json", "definitions/rule.json", "data/underforge/horizon/blocks/a.json"]
        self.files |= {file: {} for file in files}
        self.broken(*(("V3", file, "file name") for file in files))


class V04Ids(Case):
    PASS = ["type", "console", "com10", "a", "a" * 64, "lpt", "nul_"]
    FAIL = ["con", "prn", "aux", "nul", "com0", "com1", "com9", "lpt0", "lpt9", "Grit", "9a", "_a", "a-b", "a.b", "", "a" * 65,
            "a\n", "é"]

    def test_reserved_list(self):
        """The whole list, so that a change to it is seen."""
        names = {"con", "prn", "aux", "nul", *(f"com{n}" for n in range(10)), *(f"lpt{n}" for n in range(10))}
        self.assertEqual(content.RESERVED, names)

    def test_references(self):
        failing = [f"underforge:{name}" for name in self.FAIL] + ["grit", "minecraft:stick", "UNDERFORGE:grit", " underforge:grit"]
        self.each(SCREEN, "gives.id", "V4", failing)
        self.each(MESH, "station", "V4", ["Hand", "", "underforge:con"])
        self.each(SCREEN, "gives.id", "V3", [None, 1, ["underforge:grit"]])

    def test_names_that_pass(self):
        for name in self.PASS:
            with self.subTest(name):
                self.files = sample()
                add_item(self.files, name)
                self.files[SCREEN]["gives"]["id"] = f"underforge:{name}"
                self.files[f"{SOURCE}/{name}.json"] = {**self.files[REED], "gives": {"id": f"underforge:{name}"}}
                del self.files[REED]
                self.files[f"{TOOL}/{name}.json"] = {"format": 1}
                del self.files[f"{RECIPE}/screen.json"], self.files[f"{RECIPE}/treadle.json"]
                self.valid()

    def test_file_names(self):
        for folder in (BLOCK, ITEM, MENU, RECIPE, MACHINE, SOURCE, TOOL):
            for name in ("con.json", "com1.json", "lpt9.json", "Grit.json", "sub/grit.json", ".json", "grit.txt", "grit.JSON"):
                with self.subTest(folder, name=name):
                    self.files = sample()
                    self.files[f"{folder}/{name}"] = b"{}"
                    self.assertIn(("V4", f"{folder}/{name}", "file name"), [p[:3] for p in self.check().problems])

    def test_file_with_a_bad_name_is_still_read(self):
        self.files[f"{TOOL}/con.json"] = {"format": 1, "cut_ticks": 0}
        self.broken(("V4", f"{TOOL}/con.json", "file name"), ("V3", f"{TOOL}/con.json", "cut_ticks"))


class V05Twice(Case):
    def test_item_and_block_item(self):
        add_item(self.files, "screen")
        self.broken(("V5", f"{ITEM}/screen.json", "file name", f"{BLOCK}/screen.json"))

    def test_item_and_block_without_item(self):
        add_block(self.files, "post", item=False)
        add_item(self.files, "post", block="underforge:post")
        self.valid()

    def test_machine_and_tool(self):
        self.files[f"{TOOL}/bench.json"] = {"format": 1}
        self.broken(("V5", f"{TOOL}/bench.json", "file name", f"{MACHINE}/bench.json"))

    def test_power_and_machine_or_source(self):
        for name in ("bench", "screen"):
            self.files[f"{POWER}/{name}.json"] = {"format": 1, "work": "carry"}
        self.broken(("V5", f"{POWER}/bench.json", "file name", f"{MACHINE}/bench.json"),
                    ("V5", f"{POWER}/screen.json", "file name", f"{SOURCE}/screen.json"))

    def test_a_source_has_its_own_ids(self):
        self.assertIn(f"{BLOCK}/screen.json", self.files)
        self.assertIn(f"{SOURCE}/screen.json", self.files)
        self.valid()


class V06References(Case):
    def test_page_message(self):
        self.files[SCREEN]["gives"]["id"] = "underforge:grti"
        self.assertEqual([str(p) for p in self.check().problems],
                         ["definitions/source/screen.json: gives.id: no item underforge:grti"])

    def test_missing(self):
        none = "underforge:none"
        self.files[SCREEN] |= {"mount": none, "needs": [none]}
        self.files[MESH]["inputs"][0]["id"] = none
        self.files[MESH]["station"] = none
        self.files[f"{RECIPE}/light.json"]["result"]["id"] = none
        self.files[f"{RECIPE}/brace.json"]["result"]["id"] = none
        self.files[f"{BLOCK}/light.json"]["menu"] = none
        self.files[f"{ITEM}/nap.json"] |= {"block": none, "crafting_remainder": none}
        self.files[f"{MACHINE}/none.json"] = {"format": 1}
        self.files[f"{TOOL}/void.json"] = {"format": 1}
        self.files[f"{POWER}/void.json"] = {"format": 1, "work": "carry"}
        self.broken(("V6", f"{POWER}/void.json", "file name", "no block"),
                    ("V6", SCREEN, "mount", "no block"), ("V6", SCREEN, "needs[0]", "no item"),
                    ("V6", MESH, "inputs[0].id", "no item"), ("V6", f"{RECIPE}/light.json", "result.id", "no item"),
                    ("V6", f"{RECIPE}/brace.json", "result.id", "no block"), ("V6", f"{BLOCK}/light.json", "menu", "no menu"),
                    ("V6", f"{ITEM}/nap.json", "block", "no block"), ("V6", f"{ITEM}/nap.json", "crafting_remainder", "no item"),
                    ("V6", f"{MACHINE}/none.json", "file name", "no block"), ("V6", f"{TOOL}/void.json", "file name", "no item"))

    def test_station(self):
        self.each(MESH, "station", "V6", ["underforge:none", "underforge:light"], ["underforge:wedge", "hand", "underforge:heel"])

    def test_a_block_without_item_is_no_item(self):
        self.each(MESH, "inputs[0].id", "V6", ["underforge:brace"], ["underforge:light"])

    def test_vanilla_ids_are_not_looked_up(self):
        self.files[f"{ITEM}/nap.json"] |= {"block": "minecraft:any", "crafting_remainder": "minecraft:any"}
        self.valid()

    def test_behaviour(self):
        self.files[BENCH]["behaviour"] = "press"
        self.broken(("V6", BENCH, "behaviour", "press"))
        with mock.patch.object(content, "BEHAVIOURS", frozenset({"press"})):
            self.valid()

    def test_loot_tables_and_tags(self):
        self.files[f"{LOOT}/light.json"]["pools"].append({"entries": [{"type": "minecraft:item", "name": "underforge:lihgt"}]})
        tag = "data/minecraft/tags/item/x.json"
        self.files[tag] = {"values": ["underforge:nap", "underforge:nip", {"id": "underforge:nup"}, "minecraft:a", "#underforge:b"]}
        self.broken(("V6", f"{LOOT}/light.json", "pools[1].entries[0].name"), ("V6", tag, "values[1]"), ("V6", tag, "values[2].id"))

    def test_a_broken_file_is_reported_once(self):
        for file in (f"{BLOCK}/screen.json", f"{ITEM}/fibre.json", f"{MENU}/bench.json", BENCH, SCREEN, RULES, MESH):
            with self.subTest(file):
                self.files = sample()
                self.files[file] = b"{"
                self.broken(("V1", file, ""))


class V07Type(Case):
    def test_type(self):
        self.each(MESH, "type", "V7", ["minecraft:crafting_shapeless", "underforge:wrok", ""], ["underforge:work"])


class V08Count(Case):
    def test_item(self):
        self.files[f"{ITEM}/grit.json"]["max_stack_size"] = 5
        self.files[MESH]["result"] = {"id": "underforge:tang", "count": 65}
        self.files[SCREEN]["gives"]["count"] = 6
        for name in ("screen", "treadle", "bench", "brace"):
            del self.files[f"{RECIPE}/{name}.json"]
        self.broken(("V8", MESH, "inputs[1].count", "stack of underforge:grit, which is 5"), ("V8", MESH, "result.count"),
                    ("V8", SCREEN, "gives.count"))
        self.files[f"{ITEM}/grit.json"]["max_stack_size"] = 6
        self.files[MESH]["result"]["count"] = 64
        self.valid()

    def test_block_item(self):
        block = f"{BLOCK}/light.json"
        self.each(f"{RECIPE}/light.json", "result.count", "V8", [65, 99], [64])
        self.files[block]["components"] = {"minecraft:max_stack_size": 16}
        self.each(f"{RECIPE}/light.json", "result.count", "V8", [17, 64], [16])
        self.files[block]["components"] = {"minecraft:max_stack_size": 99}
        self.each(f"{RECIPE}/light.json", "result.count", "V8", [], [99])
        self.files[block]["components"] = {"!minecraft:max_stack_size": {}}
        self.each(f"{RECIPE}/light.json", "result.count", "V8", [2], [1])
        self.files[block]["components"] = {"minecraft:max_stack_size": 0}
        self.broken(("V3", block, 'components["minecraft:max_stack_size"]'))

    def test_anchor(self):
        self.each(f"{RECIPE}/brace.json", "result.count", "V8", [2, 64, 99], [1])
        del self.files[f"{RECIPE}/brace.json"]["result"]["count"]
        self.valid()


class V09Result(Case):
    def test_not_an_item(self):
        self.each(f"{RECIPE}/light.json", "result.id", "V9", ["underforge:brace"], ["underforge:light"])

    def test_anchor(self):
        self.each(f"{RECIPE}/brace.json", "result.id", "V9", ["underforge:light", "underforge:tang"], ["underforge:brace"])


class V10Circles(Case):
    def add(self, name, result, *inputs):
        for item in (result, *inputs):
            if f"{ITEM}/{item}.json" not in self.files:
                add_item(self.files, item)
        self.files[f"{RECIPE}/{name}.json"] = recipe(result, {i: 1 for i in inputs}, tier=3)

    def test_own_result(self):
        self.add("a", "a", "b", "a")
        self.broken(("V10", f"{RECIPE}/a.json", "inputs[1].id", "underforge:a -> underforge:a"))

    def test_two(self):
        self.add("a", "a", "b")
        self.add("b", "b", "a")
        self.broken(("V10", f"{RECIPE}/a.json", "inputs[0].id", "underforge:b -> underforge:a -> underforge:b"),
                    ("V10", f"{RECIPE}/b.json", "inputs[0].id"))

    def test_long_circle_names_only_its_own_inputs(self):
        self.add("a", "a", "c", "fibre")
        self.add("b", "b", "a")
        self.add("c", "c", "grit", "b")
        self.add("d", "d", "a", "b")
        self.broken(("V10", f"{RECIPE}/a.json", "inputs[0].id"), ("V10", f"{RECIPE}/b.json", "inputs[0].id"),
                    ("V10", f"{RECIPE}/c.json", "inputs[1].id"))

    def test_harmless_packing_is_still_a_circle(self):
        self.add("pack", "bale", "fibre")
        self.files[f"{RECIPE}/pack.json"]["inputs"][0]["count"] = 9
        self.add("unpack", "fibre", "bale")
        self.files[f"{RECIPE}/unpack.json"]["result"]["count"] = 9
        self.broken(("V10", f"{RECIPE}/pack.json", "inputs[0].id"), ("V10", f"{RECIPE}/unpack.json", "inputs[0].id"))

    def test_joining_ways_are_no_circle(self):
        self.add("a", "a", "fibre")
        self.add("b", "b", "a", "fibre")
        self.add("c", "c", "a", "b")
        self.add("c2", "c", "b", "fibre")
        self.valid()

    def test_sources_are_not_in_the_graph(self):
        """The grit screen is made from grit."""
        self.assertIn({"id": "underforge:grit", "count": 6}, self.files[f"{RECIPE}/screen.json"]["inputs"])
        self.valid()

    def test_long_chain(self):
        for n in range(1500):
            self.files[f"{RECIPE}/r{n}.json"] = recipe(f"r{n + 1}", {f"r{n}": 1})
        with mock.patch.object(content.Content, "check_assets"):
            self.assertEqual({p.rule for p in self.check().problems}, {"V6"})


class V11Stations(Case):
    def test_same_items(self):
        other = f"{RECIPE}/other.json"
        self.files[other] = recipe("tang", {"nap": 9, "grit": 1, "fibre": 1}, "underforge:bench", 2)
        self.broken(("V11", other, "inputs", MESH))
        for change in ({"station": "hand"}, {"station": "underforge:heel"}, {"inputs": self.files[other]["inputs"][:2]}):
            with self.subTest(change):
                self.files[other] = recipe("tang", {"nap": 9, "grit": 1, "fibre": 1}, "underforge:bench", 2) | change
                self.valid()

    def test_too_many_inputs(self):
        self.files[MESH]["inputs"].append({"id": "underforge:tang"})
        self.broken(("V11", MESH, "inputs", "4 inputs, but underforge:bench has 3"))
        self.files[MESH]["station"] = "underforge:heel"
        self.valid()


class V12Periods(Case):
    def test_site_full(self):
        self.files[RULES]["site_full"] = 7
        self.files[f"{SOURCE}/mesh_loud.json"]["period"] = self.files[f"{SOURCE}/mesh_still.json"]["period"] = 700
        self.files[SCREEN]["loud_period"] = {"num": 7, "den": 1}
        self.broken(("V12", SCREEN, "period", "600 cannot be divided by site_full 7"))
        self.files[SCREEN]["period"] = 14
        self.valid()

    def test_loud(self):
        self.files[SCREEN]["period"] = 602
        self.broken(("V12", SCREEN, "loud_period"))
        self.files[SCREEN]["period"] = 604
        self.valid()

    def test_stroke_is_free(self):
        self.files[REED]["period"] = 61
        self.valid()


class V13Mounts(Case):
    LOUD, STILL = f"{SOURCE}/mesh_loud.json", f"{SOURCE}/mesh_still.json"

    def test_only_loud_with_still(self):
        for a in ("any", "loud", "still"):
            for b in ("any", "loud", "still"):
                with self.subTest(a=a, b=b):
                    self.files[self.LOUD]["hum"], self.files[self.STILL]["hum"] = a, b
                    if {a, b} == {"loud", "still"}:
                        self.valid()
                    else:
                        self.broken(("V13", self.STILL, "hum", self.LOUD))

    def test_default_is_any(self):
        del self.files[self.STILL]["hum"]
        self.broken(("V13", self.STILL, "hum"))

    def test_three(self):
        third = f"{SOURCE}/mesh_third.json"
        self.files[third] = {**self.files[self.LOUD]}
        self.broken(("V13", third, "hum", self.LOUD))

    def test_holds_and_site(self):
        self.files[self.STILL] |= {"holds": 9, "site": "mesh"}
        self.broken(("V13", self.STILL, "holds"), ("V13", self.STILL, "site"))

    def test_timed_with_stroke(self):
        still = self.files[self.STILL]
        still["work"] = "stroke"
        del still["holds"], still["site"]
        self.broken(("V13", self.STILL, "holds"), ("V13", self.STILL, "site"))


class V14Rooms(Case):
    def test_source(self):
        self.each(SCREEN, "place", "V14", ["room"], ["face"])
        self.each(REED, "place", "V14", ["face"], ["room"])
        del self.files[REED]["place"]
        self.broken(("V14", REED, "place"))

    def test_machine(self):
        heel = f"{MACHINE}/heel.json"
        del self.files[heel]["place"]
        self.broken(("V14", heel, "place"))
        self.files[heel]["place"] = "room"
        self.files[BENCH]["place"] = "room"
        self.broken(("V14", BENCH, "place"))

    def test_other_blocks_are_free(self):
        """A brace has no item and is not in the room. A light has an item. Neither is a mount or a machine."""
        self.assertIs(self.files[f"{BLOCK}/brace.json"]["item"], False)
        self.assertNotIn("item", self.files[f"{BLOCK}/light.json"])
        self.valid()


class V15Menus(Case):
    MENU = f"{MENU}/bench.json"

    def test_slots(self):
        self.files[BENCH]["slots"] = {"input": 4, "output": 2}
        self.broken(("V15", self.MENU, "slots"), ("V15", self.MENU, "inputs"), ("V15", self.MENU, "results"))
        self.files[self.MENU] = {"slots": 6, "inputs": [0, 1, 2, 3], "results": [4, 5], "data_slots": 1}
        self.valid()

    def test_lists(self):
        self.each(self.MENU, "inputs", "V15", [[], [0, 1], [0, 2, 1]], [[0, 1, 2]])
        del self.files[self.MENU]["results"]
        self.broken(("V15", self.MENU, "results", "[] is not [3]"))

    def test_menu_and_slots_go_together(self):
        del self.files[f"{BLOCK}/bench.json"]["menu"]
        self.broken(("V15", f"{BLOCK}/bench.json", "menu", "missing"))
        self.files = sample()
        self.files[f"{BLOCK}/heel.json"]["menu"] = "underforge:bench"
        self.broken(("V15", f"{BLOCK}/heel.json", "menu", "no slots"))

    def test_a_machine_with_energy_shows_its_numbers_in_a_menu_of_its_own(self):
        self.files[BENCH] |= {"energy": {"capacity": 100, "per_tick": 5}, "sides": {"back": "energy"}}
        self.broken(("V15", self.MENU, "data_slots", "0 is not 4"))
        self.files[f"{MENU}/other.json"] = self.files.pop(self.MENU) | {"data_slots": 4}
        self.files[f"{BLOCK}/bench.json"]["menu"] = "underforge:other"
        self.broken(("V15", f"{BLOCK}/bench.json", "menu", "underforge:other is not underforge:bench"))

    def test_menu_of_another_block_is_free(self):
        self.files[f"{MENU}/shelf.json"] = {"slots": 27}
        self.files[f"{BLOCK}/light.json"]["menu"] = "underforge:shelf"
        self.valid()


class V16Tiers(Case):
    def test_input_from_recipe_and_station(self):
        self.files[f"{RECIPE}/deep.json"] = recipe("tang", {"close_mesh": 1}, "underforge:treadle", 1)
        self.files[f"{MACHINE}/treadle.json"] = {"format": 1}
        deep = f"{RECIPE}/deep.json"
        self.broken(("V16", deep, "tier", "1 is lower than tier 2 of the input underforge:close_mesh"))
        self.files[deep]["tier"] = 2
        self.valid()
        self.files[deep] = recipe("tang", {"fibre": 1}, "underforge:treadle", 0)
        self.broken(("V16", deep, "tier", "station underforge:treadle"))

    def test_input_from_source(self):
        """Tang comes from the mesh, which has tier 2; the reed is a fixture, so fibre has tier 0."""
        file = f"{RECIPE}/bar.json"
        add_item(self.files, "bar")
        self.files[file] = recipe("bar", {"tang": 4, "fibre": 1}, tier=1)
        self.broken(("V16", file, "tier", "tier 2 of the input underforge:tang"))
        self.files[file]["tier"] = 2
        self.valid()

    def test_needs_count_for_a_source(self):
        file = f"{RECIPE}/bar.json"
        self.files[REED]["needs"] = ["underforge:close_mesh"]
        self.assertEqual({p[:3] for p in self.check().problems if "input underforge:fibre" in p.text},
                         {("V16", f"{RECIPE}/{name}.json", "tier") for name in "wedge screen treadle bench light brace".split()})
        self.assertNotIn(file, self.files)

    def test_lowest_way_counts(self):
        file = f"{RECIPE}/bar.json"
        add_item(self.files, "bar")
        self.files[file] = recipe("bar", {"tang": 4}, tier=1)
        self.files[f"{RECIPE}/tang.json"] = recipe("tang", {"grit": 4}, tier=1)
        self.valid()


class V17Assets(Case):
    def test_missing_files(self):
        light = f"{BLOCK}/light.json"
        for file, *expected in [
                (f"{ASSETS}/blockstates/light.json", light, "blockstate"),
                (f"{ASSETS}/items/light.json", light, "item definition"),
                (f"{LOOT}/light.json", light, "loot table"),
                (f"{ASSETS}/textures/block/light.png", f"{ASSETS}/models/block/light.json", "textures.layer0"),
                (f"{ASSETS}/items/nap.json", f"{ITEM}/nap.json", "item definition"),
                (f"{ASSETS}/models/item/nap.json", f"{ASSETS}/items/nap.json", "model.model")]:
            with self.subTest(file):
                self.files = sample()
                del self.files[file]
                self.broken(("V17", *expected, f"{file} is missing"))

    def test_blockstate_and_item_share_a_model(self):
        del self.files[f"{ASSETS}/models/block/light.json"]
        self.broken(("V17", f"{ASSETS}/blockstates/light.json", 'variants[""].model'),
                    ("V17", f"{ASSETS}/items/light.json", "model.model"))

    def test_names(self):
        for key in ("block.underforge.light", "block.underforge.brace", "item.underforge.nap", "tier.underforge.2"):
            for value in (None, "", 1):
                with self.subTest(key, value=value):
                    self.files = sample()
                    self.files[LANG][key] = value
                    self.broken(("V17", LANG, f'["{key}"]'))
        self.files = sample()
        del self.files[LANG]
        self.assertEqual({p.rule for p in self.check().problems}, {"V17"})

    def test_block_item_with_its_own_name(self):
        self.files[f"{BLOCK}/light.json"]["use_block_description_prefix"] = False
        self.broken(("V17", LANG, '["item.underforge.light"]'))

    def test_block_without_item_needs_no_item_files(self):
        self.assertNotIn(f"{LOOT}/brace.json", self.files)
        self.assertNotIn(f"{ASSETS}/items/brace.json", self.files)
        self.valid()

    def test_empty_files(self):
        self.files[f"{ASSETS}/blockstates/light.json"] = {}
        self.files[f"{ASSETS}/items/light.json"] = {"model": {"type": "minecraft:empty"}}
        self.files[f"{LOOT}/light.json"] = {"type": "minecraft:block", "pools": []}
        self.broken(("V17", f"{ASSETS}/blockstates/light.json", "model"), ("V17", f"{ASSETS}/items/light.json", "model"),
                    ("V17", f"{LOOT}/light.json", "pools"))

    def test_model_references(self):
        model = f"{ASSETS}/models/block/light.json"
        self.files[model] = {"parent": "underforge:block/none", "textures": {
            "a": "#b", "b": "undreforge:block/light", "c": {"sprite": "underforge:block/none"}, "d": "block/stone"}}
        self.broken(("V17", model, "parent"), ("V17", model, "textures.b"), ("V17", model, "textures.c"))

    def test_case_of_a_file_name(self):
        """Windows would find this file; the game would not."""
        del self.files[f"{ASSETS}/textures/item/nap.png"]
        self.files[f"{ASSETS}/textures/item/Nap.png"] = b""
        self.broken(("V17", f"{ASSETS}/models/item/nap.json", "textures.layer0"))


class All(Case):
    def test_page_examples_are_used(self):
        self.assertEqual(len(page_examples()), 16)
        self.assertLessEqual(set(page_examples()), set(self.files))

    def test_every_error_at_once_in_order(self):
        self.files[SCREEN]["period"] = 0
        self.files[SCREEN]["gives"]["id"] = "underforge:grti"
        self.files[MESH]["time"] = 2.0
        self.files[REED] = b"["
        self.broken(("V3", SCREEN, "period"), ("V6", SCREEN, "gives.id"), ("V3", MESH, "time"), ("V1", REED, ""))
        files = [p.file for p in self.check().problems]
        self.assertEqual(files, sorted(files))

    def test_odd_values_do_not_crash(self):
        """Every field of every file, replaced by each kind of value."""
        odd = [None, True, 0, -1, 2.5, "", "x", "underforge:con", [], [[]], [None], {}, {"": None}, 10 ** 200]
        whole = encode(self.files)
        for file in whole:
            if not file.endswith(".json") or file.startswith("assets/") and not file.endswith("/light.json"):
                continue
            # Every key and list entry, as a way to its parent and the key itself.
            places, queue = [], [()]
            for way in queue:
                value = self.files[file]
                for step in way:
                    value = value[step]
                inner = value if isinstance(value, dict) else range(len(value)) if isinstance(value, list) else ()
                queue += [(*way, step) for step in inner]
                places += [(way, step) for step in inner]
            for way, last in places:
                for new in odd:
                    changed = json.loads(whole[file])
                    target = changed
                    for step in way:
                        target = target[step]
                    target[last] = new
                    for problem in content.Content(whole | {file: json.dumps(changed).encode()}).problems:
                        str(problem).encode("ascii")


class Quests(Case):
    def test_quests_belong_to_another_tool(self):
        """definitions/quest/ is neither checked nor generated, and does not change the fingerprint."""
        before = content.generate(self.check())
        self.files |= {"definitions/quest/reed.json": {"format": 9}, "definitions/quest/con.json": b"{", "definitions/quest/a.txt": b""}
        self.valid()
        self.assertEqual(content.generate(self.check()), before)


class Generate(Case):
    def text(self):
        return content.generate(self.check())

    def test_order_and_layout_do_not_matter(self):
        text = self.text()
        self.files = dict(reversed(self.files.items()))
        self.files[SCREEN] = json.dumps(dict(reversed(self.files[SCREEN].items())), indent=3).encode()
        self.assertEqual(self.text(), text)

    def test_sorted_by_id(self):
        add_item(self.files, "a_tool")
        self.files[f"{TOOL}/a_tool.json"] = {"format": 1}
        text = self.text()
        for table, count in (("BLOCKS", 11), ("MACHINES", 2), ("SOURCES", 4), ("TOOLS", 4), ("POWER", 3)):
            rows = re.findall(r'^        id: "(.*)"', text.split(f"static {table}")[1].split("\n];")[0], re.M)
            self.assertEqual(len(rows), count)
            self.assertEqual(rows, sorted(rows))

    def test_fingerprint(self):
        """Covers data and definitions, not assets."""
        print_of = lambda: self.check().fingerprint()  # noqa: E731
        first = print_of()
        self.files[LANG]["other"] = "Other"
        self.assertEqual(print_of(), first)
        self.files[MESH]["time"] += 1
        second = print_of()
        self.files[f"{TOOL}/wedge.json"]["cut_ticks"] += 1
        self.assertEqual(len({first, second, print_of()}), 3)

    def test_empty(self):
        self.files = {}
        self.assertIn("RULES: Option<Rules> = None;", self.text())

    def test_refuses_broken_content(self):
        self.files[SCREEN]["period"] = 0
        with self.assertRaises(ValueError):
            self.text()


class Shipped(unittest.TestCase):
    """The content in mods/underforge."""

    def setUp(self):
        self.content = content.Content(content.read_files(content.CONTENT))

    def test_valid(self):
        self.assertEqual([str(p) for p in self.content.problems], [])
        self.assertIn("underforge:light", self.content.block)
        self.assertIn("underforge:nap", self.content.item)

    def test_page_shows_the_files_that_ship(self):
        for path, example in page_examples().items():
            if path in self.content.json:
                self.assertEqual(self.content.json[path], example, path)

    def test_textures_come_from_their_script(self):
        textures = content.CONTENT / ASSETS / "textures"
        drawn = content_art.render()
        self.assertEqual(sorted(drawn), sorted(p.relative_to(textures).as_posix() for p in textures.rglob("*.png")))
        for name, data in drawn.items():
            self.assertEqual((textures / name).read_bytes(), data, name)

    def test_rock_is_readable_and_darker_with_depth(self):
        def brightness(name):
            pixels = [art_samples.PALETTE[key] for row in content_art.rock(name).rows for key in row]
            return sum(sum(k * v for k, v in zip((0.2126, 0.7152, 0.0722), bytes.fromhex(p))) for p in pixels) / len(pixels)

        loose, bowed, folded = map(brightness, ("loose_leaf", "bowed_leaf", "folded_leaf"))
        self.assertGreater(loose, bowed + 10)
        self.assertGreater(bowed, folded + 10)
        self.assertGreater(folded, 70)


class CommandLine(Case):
    def setUp(self):
        super().setUp()
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root, self.output = Path(folder.name) / "content", Path(folder.name) / "generated.rs"
        write(self.root, self.files)

    def run_tool(self, *args):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            try:
                code = content.main(["--root", str(self.root), *args])
            except SystemExit as e:
                code = e.code
        return code, out.getvalue() + err.getvalue()

    def test_generate_and_check(self):
        make = "generate", "--output", str(self.output)
        self.assertEqual(self.run_tool(*make, "--check")[0], 1)
        self.assertFalse(self.output.exists())
        self.assertEqual(self.run_tool(*make)[0], 0)
        self.assertNotIn(b"\r", self.output.read_bytes())
        self.assertEqual(self.output.read_text(), content.generate(self.check()))
        self.output.write_bytes(self.output.read_bytes().replace(b"\n", b"\r\n"))
        self.assertEqual(self.run_tool(*make, "--check")[0], 0)
        (self.root / TOOL / "wedge.json").write_text('{"format": 1, "cut_ticks": 81}')
        before = self.output.read_bytes()
        code, text = self.run_tool(*make, "--check")
        self.assertEqual(code, 1)
        self.assertIn("out of date", text)
        self.assertEqual(self.output.read_bytes(), before)

    def test_problems_are_printed(self):
        (self.root / SCREEN).write_text('{"format": 1')
        (self.root / MESH).write_text("[]")
        for args in (["check"], ["generate", "--output", str(self.output)]):
            code, text = self.run_tool(*args)
            self.assertEqual(code, 1)
            self.assertIn(f"{SCREEN}: not JSON at line 1", text)
            self.assertIn(f"{MESH}: not a JSON object", text)
        self.assertFalse(self.output.exists())

    def test_each_kind_of_mistake_names_its_file_and_field(self):
        """Unknown field, missing reference and duplicate id, as they appear on the console."""
        (self.root / SCREEN).write_text(json.dumps(self.files[SCREEN] | {
            "perod": 600, "gives": {"id": "underforge:grti"}}))
        write(self.root, {f"{ITEM}/light.json": {"template": "minecraft:stick", "max_stack_size": 64}})
        code, text = self.run_tool("check")
        self.assertEqual(code, 1)
        self.assertEqual(sorted(line for line in text.splitlines() if line.startswith((ITEM, SCREEN))), [
            f"{ITEM}/light.json: file name: underforge:light is already the item of {BLOCK}/light.json",
            f"{SCREEN}: gives.id: no item underforge:grti",
            f"{SCREEN}: perod: unknown field"])

    def test_safe_arguments(self):
        self.assertEqual(self.run_tool("generate")[0], 2)
        self.root = self.root / "missing"
        self.assertEqual(self.run_tool("check")[0], 2)

    def test_empty_folder(self):
        self.root = self.root / "empty"
        self.root.mkdir()
        self.assertEqual(self.run_tool("check")[0], 0)


if __name__ == "__main__":
    unittest.main()
