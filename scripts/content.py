#!/usr/bin/env python3
"""Checks Underforge's content files and generates the Rust tables. Python 3.10+, standard library only.

    python scripts/content.py check              report every broken rule
    python scripts/content.py generate           check, then write crates/content/src/generated.rs
    python scripts/content.py generate --check   check, then fail if that file is out of date

The fields and rules V1 to V17 are in docs/api/content-format.md. That page is the authority; the rule numbers below
refer to it. This tool sees only the files. It cannot know whether a vanilla id or component exists, or what the native
adapter registers. It leaves out definitions/quest/, which scripts/generate_quests.py owns.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import re
import sys
from pathlib import Path
from typing import NamedTuple

ROOT = Path(__file__).resolve().parent.parent
CONTENT = ROOT / "mods" / "underforge"
GENERATED = ROOT / "crates" / "content" / "src" / "generated.rs"

FORMAT = 1
RECIPE_TYPE = "underforge:work"
# The names in BEHAVIOURS in mods/underforge/src/machinery.rs. No shipped machine needs one yet.
BEHAVIOURS: frozenset[str] = frozenset()

NAME = re.compile(r"[a-z][a-z0-9_]{0,63}")
SITE = re.compile(r"[a-z][a-z0-9_]*")
VANILLA = re.compile(r"minecraft:[a-z0-9_./-]+")
COMPONENT = re.compile(r"!?[a-z0-9_.-]+:[a-z0-9_./-]+")
RESERVED = {"con", "prn", "aux", "nul"} | {f"{port}{n}" for port in ("com", "lpt") for n in range(10)}

ASSETS = "assets/underforge"
LANG = f"{ASSETS}/lang/en_us.json"
RULES = "definitions/rules.json"
QUESTS = "definitions/quest/"
FOLDERS = {
    "block": "data/underforge/horizon/block",
    "item": "data/underforge/horizon/item",
    "menu": "data/underforge/horizon/menu",
    "recipe": "data/underforge/recipe",
    "machine": "definitions/machine",
    "source": "definitions/source",
    "tool": "definitions/tool",
    "power": "definitions/power",
}

# Every field Horizon accepts at the revision in docs/development/horizon-toolchain.md; it refuses others. Values are
# checked only for the fields that our format page describes. Review these lists when the revision changes.
BLOCK_FIELDS = set(
    "template growing_plant properties shapes collision_shapes outline_context_shapes collision_context_shapes "
    "interaction_shapes state_light state_properties default_state connects_to thickness wood_type wall_block "
    "attachment_direction sign_text_color sign_text_glow base_block scaffolding_collision shapes_from_block_entity "
    "suspicious_stew_effects item use_block_description_prefix open_sound close_sound block_item pick_item components "
    "menu".split())
PROPERTY_FIELDS = set(
    "hardness explosion_resistance light dynamic_light requires_tool friction map_color sounds random_ticks "
    "render_shape push_reaction occludes destroy_overlay instrument ignited_by_lava replaceable skip_same_block_faces "
    "redstone_conductor".split())
ITEM_FIELDS = set("template max_stack_size rarity components crafting_remainder block arm_pose shrink_after_ticks".split())
MENU_FIELDS = set("slots data_slots results inputs crafting links player_equipment".split())

MACHINE_BEAT = 20  # ticks between two deliveries of power, as in mods/underforge/src/machinery.rs
MACHINE_DATA = 4  # numbers that a machine shows in its window

MAX_DEPTH = 100  # serde_json, which reads these files in the game, stops at 128.
HUGE = 10 ** 100


class Problem(NamedTuple):
    rule: str
    file: str
    field: str
    text: str

    def __str__(self):
        return f"{self.file}: {self.field + ': ' if self.field else ''}{self.text}"


class _Bad:
    """Stands for a value that was already reported, so that later rules can leave it alone."""

    def __repr__(self):
        return "BAD"


BAD = _Bad()
REQUIRED = object()


# ------------------------------------------------------------------- reading

class Object(dict):
    """A JSON object that remembers which keys were repeated."""
    repeated: tuple = ()


def _pairs(pairs):
    made = Object(pairs)
    if len(made) != len(pairs):
        keys = [k for k, _ in pairs]
        made.repeated = tuple(k for k in made if keys.count(k) > 1)
    return made


def _integer(text):
    # Python refuses to convert very long numbers. The exact value does not matter: no field allows it.
    return int(text) if len(text) <= 100 else -HUGE if text[0] == "-" else HUGE


def _constant(text):
    raise ValueError(f"{text} is not a JSON number")


def parse(data: bytes) -> object:
    """Strict JSON. Raises ValueError with the reason."""
    if data.startswith(b"\xef\xbb\xbf"):
        raise ValueError("starts with a byte order mark; save it as UTF-8 without one")
    try:
        text = data.decode("utf-8")
    except UnicodeDecodeError as e:
        raise ValueError(f"not UTF-8 at byte {e.start}") from None
    depth, quoted = 0, False
    for token in re.finditer(r'\\.|["\[\]{}]', text, re.DOTALL):
        c = token[0]
        if c == '"':
            quoted = not quoted
        elif not quoted and c in "[{":
            depth += 1
            if depth > MAX_DEPTH:
                raise ValueError(f"nested more than {MAX_DEPTH} levels deep")
        elif not quoted and c in "]}":
            depth -= 1
    try:
        return json.loads(text, object_pairs_hook=_pairs, parse_int=_integer, parse_constant=_constant)
    except json.JSONDecodeError as e:
        raise ValueError(f"not JSON at line {e.lineno} column {e.colno}: {e.msg}") from None


def show(value) -> str:
    """A value for a message: JSON, ASCII only and short."""
    if type(value) is int and abs(value) >= HUGE:
        return "a number of 100 digits or more"
    text = json.dumps(value)
    return text if len(text) <= 90 else text[:87] + "..."


def join(path: str, key: str) -> str:
    if not re.fullmatch(r"\w+", key, re.ASCII):
        return f"{path}[{show(key)}]"
    return f"{path}.{key}" if path else key


def walk(value, path=""):
    """Every value in a parsed file with its field path."""
    yield path, value
    if isinstance(value, dict):
        for key, child in value.items():
            yield from walk(child, join(path, key))
    elif isinstance(value, list):
        for i, child in enumerate(value):
            yield from walk(child, f"{path}[{i}]")


def model_ids(value):
    """The models that a blockstate or item definition names, with their field paths."""
    return [(path, v) for path, v in walk(value) if type(v) is str and re.search(r"(^|\.)(model|base)$", path)]


def read_files(root: Path) -> dict[str, bytes]:
    """The content files under `root`, by path. Only JSON is read; for other files the name is enough."""
    files = {}
    for top in ("assets", "data", "definitions"):
        for path in sorted((root / top).rglob("*")):
            if not path.is_dir():
                files[path.relative_to(root).as_posix()] = path.read_bytes() if path.suffix == ".json" else b""
    return files


# -------------------------------------------------------------------- fields

class Fields:
    """Reads one JSON object field by field and reports what is wrong with each (V3, V4)."""

    def __init__(self, content: Content, file: str, value: dict, path: str = "", others=()):
        self.content, self.file, self.value, self.path = content, file, value, path
        self.known = set(others)

    def bad(self, name: str, text: str, rule="V3"):
        return self.content.bad(rule, self.file, join(self.path, name), text)

    def raw(self, name, default=REQUIRED):
        self.known.add(name)
        if name in self.value:
            return self.value[name]
        return self.bad(name, "missing") if default is REQUIRED else default

    def read(self, name, default, problem_of):
        value = self.raw(name, default)
        if name not in self.value:
            return value
        problem = problem_of(value)
        return self.bad(name, problem) if problem else value

    def integer(self, name, low, high, default=REQUIRED):
        return self.read(name, default, lambda v: integer_problem(v, low, high))

    def word(self, name, words, default=REQUIRED):
        return self.read(name, default, lambda v: None if type(v) is str and v in words else
                         f"{show(v)} is not one of {', '.join(map(show, words))}")

    def boolean(self, name, default=REQUIRED):
        return self.read(name, default, lambda v: None if type(v) is bool else f"{show(v)} is not true or false")

    def text(self, name, pattern, expected, default=REQUIRED):
        return self.read(name, default, lambda v: None if type(v) is str and pattern.fullmatch(v) else
                         f"{show(v)} is not {expected}")

    def id(self, name, default=REQUIRED):
        """One of our ids."""
        value = self.raw(name, default)
        return self.content.id(self.file, join(self.path, name), value) if name in self.value else value

    def object(self, name, default=REQUIRED):
        """The fields of a nested object, or BAD, or the default."""
        value = self.read(name, default, lambda v: None if isinstance(v, dict) else f"{show(v)} is not an object")
        return Fields(self.content, self.file, value, join(self.path, name)) if isinstance(value, dict) else value

    def list(self, name, low, high, default=REQUIRED):
        """Pairs of field path and value, or BAD."""
        def problem(v):
            if not isinstance(v, list):
                return f"{show(v)} is not a list"
            return None if low <= len(v) <= high else f"{len(v)} entries, not between {low} and {high}"
        value = self.read(name, default, problem)
        return BAD if value is BAD else [(f"{join(self.path, name)}[{i}]", v) for i, v in enumerate(value)]

    def done(self):
        for name in self.value:
            if name not in self.known:
                self.bad(name, "unknown field")


def integer_problem(value, low, high) -> str | None:
    if type(value) is not int:  # bool is a subclass of int
        return f"{show(value)} is not an integer"
    return None if low <= value <= high else f"{show(value)} is not between {low} and {high}"


class Stack(NamedTuple):
    path: str
    id: object
    count: object


# --------------------------------------------------------------------- rules

class Content:
    """All content files. Reads every file first, then checks the rules that join files."""

    def __init__(self, files: dict[str, bytes]):
        self.files = {f: data for f, data in files.items() if not f.startswith(QUESTS)}
        self.problems: list[Problem] = []
        self.json = {f: self.load(f) for f in sorted(self.files) if f.endswith(".json")}
        # Each table maps an id to its file's values. Files with a bad name are checked but not listed.
        self.block, self.item, self.menu, self.recipe, self.machine, self.source, self.tool, self.power = (
            self.table(kind) for kind in FOLDERS)
        self.rules = self.read_rules(self.json[RULES]) if RULES in self.json else None
        for check in (self.check_places, self.check_references, self.check_circles, self.check_stations,
                      self.check_sources, self.check_rooms, self.check_menus, self.check_tiers, self.check_assets):
            check()
        self.problems = sorted(dict.fromkeys(self.problems), key=lambda p: p.file)

    def bad(self, rule, file, field, text):
        self.problems.append(Problem(rule, file, field, text))
        return BAD

    def load(self, file):
        """V1 for one file."""
        try:
            value = parse(self.files[file])
        except (ValueError, RecursionError) as e:
            return self.bad("V1", file, "", str(e))
        if not isinstance(value, dict):
            return self.bad("V1", file, "", "not a JSON object")
        for path, v in walk(value):
            for key in v.repeated if isinstance(v, dict) else ():
                self.bad("V1", file, join(path, key), "repeated key")
            if isinstance(v, float) and not math.isfinite(v):
                self.bad("V3", file, path, "the number is too large")
            for text in [v] if isinstance(v, str) else v if isinstance(v, dict) else ():
                if any("\ud800" <= c <= "\udfff" for c in text):
                    self.bad("V1", file, path, f"{show(text)} has half of a surrogate pair, which is not Unicode text")
        return value

    def id(self, file, field, value):
        """V4: `value` as one of our ids."""
        if type(value) is not str:
            return self.bad("V3", file, field, f"{show(value)} is not an id")
        name = value.removeprefix("underforge:")
        if name == value or not NAME.fullmatch(name):
            return self.bad("V4", file, field, f"{show(value)} is not an id such as underforge:close_mesh")
        if name in RESERVED:
            return self.bad("V4", file, field, f"{show(value)} uses a name that Windows reserves")
        return value

    def table(self, kind):
        found, folder = {}, FOLDERS[kind] + "/"
        for file in sorted(f for f in self.files if f.startswith(folder)):
            name = file[len(folder):]
            if not name.endswith(".json"):
                self.bad("V4", file, "file name", "does not end in .json")
                continue
            id = self.id(file, "file name", "underforge:" + name.removesuffix(".json"))
            value = self.json[file]
            # A file that cannot be read still defines its id, so that references to it are not reported too.
            record = {"file": file}
            if value is not BAD:
                record |= getattr(self, f"read_{kind}")(file, value)
            if id is not BAD:
                found[id] = record
        return found

    def check_places(self):
        """A file in a folder that nothing reads would be ignored without a word."""
        known = tuple(folder + "/" for folder in FOLDERS.values())
        for file in self.files:
            if file.startswith(("definitions/", "data/underforge/horizon/")) and file != RULES and not file.startswith(known):
                self.bad("V3", file, "file name", "not in a folder that the content format describes")

    # Horizon's files: names of all fields, values of the ones the format page describes.

    def components(self, f: Fields, refused=()):
        components = f.object("components", None)
        if components is None or components is BAD:
            return {}
        for key, value in components.value.items():
            if not COMPONENT.fullmatch(key):
                components.bad(key, "not a component id such as minecraft:food")
            elif key.lstrip("!") in refused:
                components.bad(key, f"set the field {key.partition(':')[2]} instead")
            elif key[0] == "!" and value != {}:
                components.bad(key, "removing a component takes the value {}")
        return components.value

    def read_block(self, file, value):
        f = Fields(self, file, value, others=BLOCK_FIELDS)
        f.text("template", VANILLA, "a vanilla id such as minecraft:stone")
        properties = f.object("properties", None)
        if properties is not None and properties is not BAD:
            properties.known |= PROPERTY_FIELDS
            properties.read("hardness", None, lambda v: None if type(v) in (int, float) and (v >= 0 or v == -1) else
                            f"{show(v)} is not a number of 0 or more, or -1")
            properties.integer("light", 0, 15, None)
            properties.boolean("requires_tool", None)
            properties.boolean("occludes", None)
            properties.done()
        for name in ("shapes", "collision_shapes"):
            shapes = f.object(name, None)
            if shapes is not None and shapes is not BAD:
                self.read_shapes(shapes)
        item = f.boolean("item", True)
        components = self.components(f)
        stack = 1 if "!minecraft:max_stack_size" in components else 64
        if "minecraft:max_stack_size" in components:
            stack = components["minecraft:max_stack_size"]
            problem = integer_problem(stack, 1, 99)
            if problem:
                stack = self.bad("V3", file, 'components["minecraft:max_stack_size"]', problem)
        if item is False and components:
            f.bad("components", "the block has no item to change")
        menu = f.id("menu", None)
        f.done()
        return {"item": item, "stack": stack, "menu": menu,
                "own_name": item is True and value.get("use_block_description_prefix") is False}

    def read_shapes(self, shapes: Fields):
        shapes.known |= {"property", "properties"}
        lists = [shapes.list("default", 0, math.inf, [])]
        values = shapes.object("values", None)
        if values is not None and values is not BAD:
            lists += [values.list(key, 0, math.inf) for key in values.value]
        elif values is None and "default" not in shapes.value:
            shapes.bad("default", "missing")
        for path, box in (entry for entries in lists if entries is not BAD for entry in entries):
            if not isinstance(box, list) or len(box) != 6 or any(type(n) not in (int, float) for n in box):
                self.bad("V3", shapes.file, path, f"{show(box)} is not a box of six numbers")
            elif any(box[axis] > box[axis + 3] for axis in range(3)):
                self.bad("V3", shapes.file, path, "the first corner is beyond the second")
        shapes.done()

    def read_item(self, file, value):
        f = Fields(self, file, value, others=ITEM_FIELDS)
        f.text("template", VANILLA, "a vanilla id such as minecraft:stick")
        stack = f.integer("max_stack_size", 1, 99)
        f.word("rarity", ("common", "uncommon", "rare", "epic"), None)
        self.components(f, ("minecraft:max_stack_size", "minecraft:rarity"))
        uses = {}
        for name in ("crafting_remainder", "block"):
            id = value.get(name)
            vanilla = type(id) is str and VANILLA.fullmatch(id)
            uses[name] = None if name not in value or vanilla else self.id(file, name, id)
        f.done()
        return {"stack": stack, "places": "block" in value, **uses}

    def read_menu(self, file, value):
        f = Fields(self, file, value, others=MENU_FIELDS)
        slots = f.integer("slots", 1, 256)
        numbers = {"slots": slots, "data_slots": value.get("data_slots", 0) if isinstance(value, dict) else BAD}
        seen = set()
        for name in ("inputs", "results"):
            entries = f.list(name, 0, 256, [])
            numbers[name] = BAD if entries is BAD else [v for _, v in entries]
            for path, slot in entries if entries is not BAD else ():
                problem = integer_problem(slot, 0, (256 if slots is BAD else slots) - 1)
                if problem:
                    numbers[name] = self.bad("V3", file, path, problem)
                elif slot in seen:
                    self.bad("V3", file, path, f"slot {slot} is listed twice")
                else:
                    seen.add(slot)
        f.done()
        return numbers

    # Our files.

    def ours(self, file, value) -> Fields | None:
        """V2. None if the file has another layout, which this tool cannot judge."""
        f = Fields(self, file, value, others=["format"])
        if "format" not in value:
            f.bad("format", f"missing; the supported format is {FORMAT}", "V2")
        elif type(value["format"]) is not int:
            f.bad("format", f"{show(value['format'])} is not an integer")
        elif value["format"] != FORMAT:
            f.bad("format", f"{show(value['format'])} is not supported; the supported format is {FORMAT}", "V2")
            return None
        return f

    def stack(self, f: Fields) -> Stack:
        made = Stack(f.path, f.id("id"), f.integer("count", 1, 99, 1))
        f.done()
        return made

    def ids_once(self, file, entries):
        """V3: no id twice. Takes pairs of field path and id."""
        seen = set()
        for path, id in entries:
            if id is not BAD and id in seen:
                self.bad("V3", file, path, f"{id} is listed twice")
            seen.add(id)

    def read_recipe(self, file, value):
        f = self.ours(file, value)
        if not f:
            return {}
        kind = f.raw("type")
        if kind is not BAD and type(kind) is not str:
            f.bad("type", f"{show(kind)} is not an id")
        elif kind is not BAD and kind != RECIPE_TYPE:
            f.bad("type", f"{show(kind)} is not {show(RECIPE_TYPE)}", "V7")
        station = f.raw("station")
        if station is not BAD and station not in ("hand", "anchor"):
            station = self.id(file, "station", station)
        inputs = f.list("inputs", 1, 9)
        stacks = []
        for path, entry in inputs if inputs is not BAD else ():
            if isinstance(entry, dict):
                stacks.append(self.stack(Fields(self, file, entry, path)))
            else:
                stacks.append(Stack(path, self.bad("V3", file, path, f"{show(entry)} is not an object"), BAD))
        self.ids_once(file, [(s.path + ".id", s.id) for s in stacks])
        result = f.object("result")
        record = {"station": station, "tier": f.integer("tier", 0, 3), "inputs": stacks,
                  "result": self.stack(result) if result is not BAD else Stack("result", BAD, BAD)}
        record["time"] = f.integer("time", 1, 72000)
        f.done()
        return record

    def read_machine(self, file, value):
        f = self.ours(file, value)
        if not f:
            return {}
        place = f.word("place", ("room",), None)
        slots = f.object("slots", None)
        if isinstance(slots, Fields):
            counts = slots.integer("input", 1, 9), slots.integer("output", 1, 9)
            slots.done()
            slots = counts
        energy = f.object("energy", None)
        if isinstance(energy, Fields):
            capacity = energy.integer("capacity", MACHINE_BEAT, 2147483647)
            use = energy.integer("per_tick", 1, (2147483647 if capacity is BAD else capacity) // MACHINE_BEAT)
            energy.done()
            energy = capacity, use
        sides = f.object("sides", None)
        setup = {}
        if isinstance(sides, Fields):
            for side in ("front", "back", "left", "right", "top", "bottom"):
                setup[side] = sides.word(side, ("input", "output", "energy", "none"), "none")
            sides.done()
        for name in ("energy", "sides"):
            if name in value and "slots" not in value:
                f.bad(name, "needs slots")
        if energy and sides is not BAD and "energy" not in setup.values():
            f.bad("sides", "a machine with energy needs a side that takes it")
        behaviour = f.read("behaviour", None, lambda v: None if type(v) is str else f"{show(v)} is not a name")
        f.done()
        return {"place": place, "slots": slots, "energy": energy, "sides": setup, "behaviour": behaviour}

    def read_source(self, file, value):
        f = self.ours(file, value)
        if not f:
            return {}
        gives = f.object("gives")
        work = f.word("work", ("timed", "stroke"))
        record = {
            "mount": f.id("mount"),
            "place": f.word("place", ("face", "room"), "face"),
            "gives": self.stack(gives) if gives is not BAD else Stack("gives", BAD, BAD),
            "work": work,
            "period": f.integer("period", 1, 1728000),
            "holds": f.integer("holds", 1, 1024, REQUIRED if work == "timed" else None),
            "site": f.text("site", SITE, "a name such as screen", REQUIRED if work == "timed" else None),
            "hum": f.word("hum", ("any", "loud", "still"), "any"),
            "loud_period": (1, 1),
            "min_distance": f.integer("min_distance", 0, 1024, 0),
        }
        for name in ("holds", "site"):
            if work == "stroke" and name in value:
                record[name] = f.bad(name, "not allowed with stroke")
        loud = f.object("loud_period", None)
        if loud is BAD:
            record["loud_period"] = BAD, BAD
        elif loud is not None:
            record["loud_period"] = loud.integer("num", 1, 100), loud.integer("den", 1, 100)
            loud.done()
        needs = f.list("needs", 0, math.inf, [])
        record["needs"] = [] if needs is BAD else [(path, self.id(file, path, id)) for path, id in needs]
        self.ids_once(file, record["needs"])
        f.done()
        return record

    def read_tool(self, file, value):
        f = self.ours(file, value)
        if not f:
            return {}
        record = {"cut_ticks": f.integer("cut_ticks", 1, 72000, None), "bay": None, "charge": None}
        charge = f.object("charge", None)
        if isinstance(charge, Fields):
            holds = charge.integer("holds", 1, 64)
            record["charge"] = {"ticks": charge.integer("ticks", 1, 72000), "holds": holds,
                                "gain": charge.integer("gain", 1, 64 if holds is BAD else holds)}
            charge.done()
            most = 64 if holds is BAD else holds
        else:
            most = 64 if charge is BAD else 0
        bay = f.object("bay", None)
        if isinstance(bay, Fields):
            block = bay.id("block", None)
            record["bay"] = {"line": bay.word("line", ("row", "strip")), "block": block,
                             "ticks": bay.integer("ticks", 1, 72000, REQUIRED if block else 0),
                             "beats": bay.integer("beats", 0, most, 0)}
            if not block and "ticks" in bay.value:
                bay.bad("ticks", "needs block")
            bay.done()
        f.done()
        return record

    def read_power(self, file, value):
        f = self.ours(file, value)
        if not f:
            return {}
        work = f.word("work", ("make", "carry", "hold"))
        record = {"work": work, "medium": f.word("medium", ("power", "dew", "brine"), "power")}
        for name, limit, user in (("per_tick", 1000000, "make"), ("capacity", 2147483647, "hold")):
            record[name] = f.integer(name, 1, limit, REQUIRED if work == user else None)
            if name in value and work is not BAD and work != user:
                record[name] = f.bad(name, f"not allowed with {work}")
        f.done()
        return record

    def read_rules(self, value):
        f = self.ours(RULES, value) if value is not BAD else None
        if not f:
            return {}
        rules = {"cut_bare": f.integer("cut_bare", 1, 72000), "site_radius": f.integer("site_radius", 1, 64),
                 "site_full": f.integer("site_full", 1, 16), "hum_radius": f.integer("hum_radius", 1, 64),
                 "hum_time": f.integer("hum_time", 1, 72000), "bay_reach": f.integer("bay_reach", 1, 64)}
        f.done()
        return rules

    # Rules that join files. A record that holds only "file" comes from a file that could not be read. Its problem,
    # and that of every BAD value, is already reported.

    def exists(self, kind, id) -> bool | None:
        """Whether an id is defined. `item` includes the items of blocks. None if a broken file hides the answer."""
        if kind == "item":
            if id in self.item:
                return True
            item = self.block[id].get("item", BAD) if id in self.block else False
            return None if item is BAD else item
        if kind == "station":
            return id in self.machine or id in self.tool
        return id in getattr(self, kind)

    def refer(self, file, field, kind, id):
        """V6"""
        if id is not None and id is not BAD and self.exists(kind, id) is False:
            self.bad("V6", file, field, f"no {'machine or tool' if kind == 'station' else kind} {id}")

    def check_count(self, file, stack: Stack):
        """V8"""
        if stack.id is BAD or stack.count is BAD or not self.exists("item", stack.id):
            return
        size = (self.item.get(stack.id) or self.block[stack.id]).get("stack", BAD)
        if size is not BAD and stack.count > size:
            self.bad("V8", file, stack.path + ".count", f"{stack.count} is more than a stack of {stack.id}, which is {size}")

    def check_references(self):
        """V5, V6, V8 and V9"""
        for id, item in self.item.items():
            if self.block.get(id, {}).get("item") is True:
                self.bad("V5", item["file"], "file name", f"{id} is already the item of {self.block[id]['file']}")
            self.refer(item["file"], "crafting_remainder", "item", item.get("crafting_remainder"))
            self.refer(item["file"], "block", "block", item.get("block"))
        for block in self.block.values():
            self.refer(block["file"], "menu", "menu", block.get("menu"))
        for id, tool in self.tool.items():
            if id in self.machine:
                self.bad("V5", tool["file"], "file name", f"{id} is already a machine in {self.machine[id]['file']}")
            self.refer(tool["file"], "file name", "item", id)
            if tool.get("bay"):
                self.refer(tool["file"], "bay.block", "block", tool["bay"]["block"])
        for id, machine in self.machine.items():
            self.refer(machine["file"], "file name", "block", id)
            behaviour = machine.get("behaviour")
            if behaviour is not None and behaviour is not BAD and behaviour not in BEHAVIOURS:
                self.bad("V6", machine["file"], "behaviour", f"no behaviour {show(behaviour)}")
        for id, power in self.power.items():
            self.refer(power["file"], "file name", "block", id)
            others = [self.machine[id]] if id in self.machine else [s for s in self.source.values() if s.get("mount") == id]
            for other in others:
                self.bad("V5", power["file"], "file name", f"{id} already works in {other['file']}")
        for source in self.source.values():
            if "mount" in source:
                self.refer(source["file"], "mount", "block", source["mount"])
                self.refer(source["file"], "gives.id", "item", source["gives"].id)
                self.check_count(source["file"], source["gives"])
                for path, id in source["needs"]:
                    self.refer(source["file"], path, "item", id)
        for recipe in self.recipe.values():
            if "station" not in recipe:
                continue
            file, station, result = recipe["file"], recipe["station"], recipe["result"]
            if station not in ("hand", "anchor"):
                self.refer(file, "station", "station", station)
            for stack in recipe["inputs"]:
                self.refer(file, stack.path + ".id", "item", stack.id)
                self.check_count(file, stack)
            if station is not BAD and result.id is not BAD:
                self.check_result(file, station == "anchor", result)
        self.check_data_references()

    def check_result(self, file, anchor, result: Stack):
        """V9, with V6 for an id that does not exist at all and V8 for the count"""
        id, field = result.id, result.path + ".id"
        if anchor:
            if id not in self.block:
                if id in self.item:
                    self.bad("V9", file, field, f"{id} is an item; the anchor builds a block")
                else:
                    self.bad("V6", file, field, f"no block {id}")
            elif self.block[id].get("item") is True:
                self.bad("V9", file, field, f'{id} has an item; the anchor builds a block with "item": false')
            if result.count is not BAD and result.count != 1:
                self.bad("V8", file, result.path + ".count", f"{result.count} is not 1, as the anchor needs")
        elif self.exists("item", id) is False and id in self.block:
            self.bad("V9", file, field, f"{id} is a block without an item; only the anchor can build it")
        else:
            self.refer(file, field, "item", id)
            self.check_count(file, result)

    def check_data_references(self):
        """V6 for our ids in loot tables and in block and item tags, which Horizon does not check for a code mod.
        Also V3 for the old name of a loot condition, about which the game says nothing."""
        for file, value in self.json.items():
            parts = file.split("/")
            if value is BAD or parts[0] != "data" or len(parts) < 4:
                continue
            if parts[2] == "loot_table":
                for path, v in walk(value):
                    if isinstance(v, dict) and "conditions" in v and re.fullmatch(r"pools\[\d+\](\.entries\[\d+\])?", path):
                        self.bad("V3", file, join(path, "conditions"),
                                 "unknown field; since 26.4 it is condition, and the game drops nothing from this table")
                    if isinstance(v, dict) and v.get("type") in ("minecraft:item", "item"):
                        self.refer_ours(file, join(path, "name"), "item", v.get("name"))
            elif parts[2] == "tags" and parts[3] in ("block", "item") and isinstance(value.get("values"), list):
                for i, v in enumerate(value["values"]):
                    inner = isinstance(v, dict)
                    self.refer_ours(file, f"values[{i}]" + ".id" * inner, parts[3], v.get("id") if inner else v)

    def refer_ours(self, file, field, kind, id):
        if type(id) is str and id.startswith("underforge:"):
            self.refer(file, field, kind, self.id(file, field, id))

    def check_circles(self):
        """V10: an input is in a circle if its item can be made, step by step, from the recipe's result."""
        makes: dict[str, set[str]] = {}
        edges = []
        for recipe in self.recipe.values():
            for stack in recipe.get("inputs", ()):
                result = recipe["result"].id
                if stack.id is not BAD and result is not BAD:
                    makes.setdefault(stack.id, set()).add(result)
                    edges.append((recipe["file"], stack.path + ".id", stack.id, result))
        for file, field, start, result in edges:
            came = {result: None}
            queue = [result]
            for id in queue:
                for other in sorted(makes.get(id, ())):
                    if other not in came:
                        came[other] = id
                        queue.append(other)
            if start in came:
                way, id = [], start
                while id:
                    way.append(id)
                    id = came[id]
                self.bad("V10", file, field, "the recipes form a circle: " + " -> ".join([start, *reversed(way)]))

    def check_stations(self):
        """V11"""
        first: dict[tuple, str] = {}
        for recipe in self.recipe.values():
            station = recipe.get("station", BAD)
            slots = self.machine.get(station, {}).get("slots")
            if not slots or slots is BAD:
                continue
            size = len(recipe["inputs"])
            if slots[0] is not BAD and size > slots[0]:
                self.bad("V11", recipe["file"], "inputs", f"{size} inputs, but {station} has {slots[0]} input slots")
            items = frozenset(s.id for s in recipe["inputs"])
            if items and BAD not in items:
                other = first.setdefault((station, items), recipe["file"])
                if other != recipe["file"]:
                    self.bad("V11", recipe["file"], "inputs", f"the same items at {station} as in {other}")

    def check_sources(self):
        """V12 and V13, and the world rules that they need"""
        if self.rules is None and any(f.startswith("definitions/") for f in self.files):
            self.bad("V3", RULES, "", "missing; definitions need the world rules")
        full = (self.rules or {}).get("site_full", BAD)
        mounts: dict[str, list[dict]] = {}
        for source in self.source.values():
            if source.get("mount", BAD) is not BAD:
                mounts.setdefault(source["mount"], []).append(source)
            if source.get("work", BAD) != "timed" or full is BAD or source["period"] is BAD:
                continue
            period, (num, den) = source["period"], source["loud_period"]
            if period % full:
                self.bad("V12", source["file"], "period", f"{period} cannot be divided by site_full {full}")
            if num is not BAD and den is not BAD and period * num % (den * full):
                self.bad("V12", source["file"], "loud_period",
                         f"period {period} times {num} cannot be divided by {den} times site_full {full}")
        for sources in mounts.values():
            for i, source in enumerate(sources):
                for other in sources[:i]:
                    hums = {source["hum"], other["hum"]}
                    if BAD not in hums and hums != {"loud", "still"}:
                        self.bad("V13", source["file"], "hum", f"works in the same rock as {other['file']} on the same mount")
                    for name in ("holds", "site"):
                        a, b = source[name], other[name]
                        if a is not BAD and b is not BAD and a != b:
                            self.bad("V13", source["file"], name, f"differs from {other['file']} on the same mount")

    def check_rooms(self):
        """V14: only for the mount of a source and the block of a machine"""
        blocks = [(s, s.get("mount", BAD)) for s in self.source.values()] + [(m, id) for id, m in self.machine.items()]
        for record, id in blocks:
            place, item = record.get("place", BAD), self.block.get(id, {}).get("item", BAD)
            if place is BAD or item is BAD:
                continue
            if place == "room" and item:
                self.bad("V14", record["file"], "place", f'"room", but the block {id} has an item')
            elif place != "room" and not item:
                self.bad("V14", record["file"], "place", f'not "room", but the block {id} has no item')

    def check_menus(self):
        """V15"""
        for id, machine in self.machine.items():
            slots, menu = machine.get("slots", BAD), self.block.get(id, {}).get("menu", BAD)
            if slots is BAD or menu is BAD:
                continue
            if slots and not menu:
                self.bad("V15", self.block[id]["file"], "menu", f"missing; the machine {id} has slots")
            elif menu and not slots:
                self.bad("V15", self.block[id]["file"], "menu", f"the machine {id} has no slots for a menu")
            if not slots or BAD in slots or "slots" not in self.menu.get(menu, {}):
                continue
            end = slots[0] + slots[1]
            wanted = {"slots": end, "inputs": list(range(slots[0])), "results": list(range(slots[0], end))}
            if machine["energy"]:
                wanted["data_slots"] = MACHINE_DATA
                if menu != id:
                    self.bad("V15", self.block[id]["file"], "menu", f"{menu} is not {id}, the name of the machine")
            for name, value in wanted.items():
                got = self.menu[menu][name]
                if got is not BAD and got != value:
                    self.bad("V15", self.menu[menu]["file"], name, f"{show(got)} is not {show(value)}, as the machine {id} needs")

    def tiers(self) -> dict[str, int]:
        """The tier of everything that can be made. The rest has none, which is a matter for the check in #32."""
        tiers = {}
        for recipe in self.recipe.values():
            if recipe.get("tier", BAD) is not BAD and recipe["result"].id is not BAD:
                id = recipe["result"].id
                tiers[id] = min(recipe["tier"], tiers.get(id, 3))
        sources = [s for s in self.source.values() if "mount" in s]
        tiers |= {id: 0 for id, machine in self.machine.items() if machine.get("place") == "room"}
        tiers |= {s["mount"]: 0 for s in sources if s["place"] == "room"}
        changed = True
        while changed:  # a tier only ever goes down, so this ends
            changed = False
            for source in sources:
                needs = [source["mount"], *(id for _, id in source["needs"])]
                if BAD not in needs and all(id in tiers for id in needs):
                    gives, tier = source["gives"].id, max(tiers[id] for id in needs)
                    if gives is not BAD and tier < tiers.get(gives, 4):
                        tiers[gives], changed = tier, True
        return tiers

    def check_tiers(self):
        """V16"""
        tiers = self.tiers()
        for recipe in self.recipe.values():
            tier = recipe.get("tier", BAD)
            if tier is BAD:
                continue
            for what, id in [("station", recipe["station"]), *(("input", s.id) for s in recipe["inputs"])]:
                if tiers.get(id, 0) > tier:
                    self.bad("V16", recipe["file"], "tier", f"{tier} is lower than tier {tiers[id]} of the {what} {id}")

    def check_assets(self):
        """V17"""
        for id, block in self.block.items():
            name = id.partition(":")[2]
            self.need_models(block["file"], "blockstate", f"{ASSETS}/blockstates/{name}.json")
            self.need_name(block["file"], f"block.underforge.{name}")
            if block.get("own_name"):
                self.need_name(block["file"], f"item.underforge.{name}")
            if block.get("item") is True:
                self.need_models(block["file"], "item definition", f"{ASSETS}/items/{name}.json")
                loot = f"data/underforge/loot_table/blocks/{name}.json"
                table = self.json.get(loot)
                if table is None:
                    self.bad("V17", block["file"], "loot table", f"{loot} is missing")
                elif table is not BAD and not any(isinstance(v, dict) and v.get("name") == id for _, v in walk(table)):
                    self.bad("V17", loot, "pools", f"does not return {id}")
        for id, item in self.item.items():
            name = id.partition(":")[2]
            self.need_models(item["file"], "item definition", f"{ASSETS}/items/{name}.json")
            self.need_name(item["file"], f"item.underforge.{name}",
                           *([f"block.underforge.{name}"] if item.get("places") else []))
        for recipe in self.recipe.values():
            if recipe.get("tier", BAD) is not BAD:
                self.need_name(recipe["file"], f"tier.underforge.{recipe['tier']}")
        for file, value in self.json.items():
            if value is BAD:
                continue
            if file.startswith((f"{ASSETS}/blockstates/", f"{ASSETS}/items/")):
                for path, model in model_ids(value):
                    self.need_file(file, path, "model", model)
            elif file.startswith(f"{ASSETS}/models/"):
                if type(value.get("parent")) is str:
                    self.need_file(file, "parent", "model", value["parent"])
                textures = value.get("textures")
                for slot, texture in textures.items() if isinstance(textures, dict) else ():
                    texture = texture.get("sprite") if isinstance(texture, dict) else texture
                    if type(texture) is str and not texture.startswith("#"):
                        self.need_file(file, join("textures", slot), "texture", texture)

    def need_models(self, user, what, file):
        """`user` needs `file`, which must name a model."""
        value = self.json.get(file)
        if value is None:
            self.bad("V17", user, what, f"{file} is missing")
        elif value is not BAD and not model_ids(value):
            self.bad("V17", file, "model", "names no model")

    def need_name(self, user, *keys):
        """An English name under any one of `keys`"""
        names = self.json.get(LANG, {})
        if names is not BAD and not any(type(names.get(k)) is str and names[k].strip() for k in keys):
            self.bad("V17", LANG, join("", keys[0]), f"missing; {user} needs a name")

    def need_file(self, file, field, kind, id):
        """A model or texture id. Vanilla's own files are not here, so those ids cannot be checked."""
        space, _, path = id.rpartition(":")
        wanted = f"{ASSETS}/{kind}s/{path}{'.json' if kind == 'model' else '.png'}"
        if space == "underforge" and wanted not in self.files:
            self.bad("V17", file, field, f"{wanted} is missing")
        elif space not in ("underforge", "minecraft", ""):
            self.bad("V17", file, field, f"{show(id)} is neither ours nor vanilla")

    def fingerprint(self) -> str:
        """SHA-256 of every parsed JSON file under data/ and definitions/ with its path. Layout and key order do not
        matter. Assets change only what a client draws, and quests have their own fingerprint, so both are left out."""
        parsed = {f: v for f, v in self.json.items() if not f.startswith("assets/")}
        text = json.dumps(parsed, sort_keys=True, separators=(",", ":"))
        return hashlib.sha256(text.encode()).hexdigest()


# ---------------------------------------------------------------------- Rust

def quote(text: str) -> str:
    # Ids and names hold only a-z, 0-9, _ and :, so there is nothing to escape.
    return f'"{text}"'


def option(value: str | None) -> str:
    return "None" if value is None else f"Some({value})"


def indent(text: str) -> str:
    return "\n".join("    " + line for line in text.split("\n"))


def struct(name: str, fields: dict) -> str:
    """A struct literal in rustfmt's layout: on one line if the fields take at most 18 characters."""
    pairs = [f"{k}: {v}" for k, v in fields.items()]
    if len(", ".join(pairs)) <= 18:
        return f"{name} {{ {', '.join(pairs)} }}"
    return "\n".join([f"{name} {{", *(indent(p) + "," for p in pairs), "}"])


def array(values: list[str]) -> str:
    """A borrowed array in rustfmt's layout: a single value hugs the brackets, several share a line of 60 characters."""
    line = ", ".join(values)
    if len(values) == 1 or "\n" not in line and len(line) <= 60:
        return f"&[{line}]"
    return "\n".join(["&[", *(indent(v) + "," for v in values), "]"])


def generate(content: Content) -> str:
    """The Rust source for valid content. Ids appear only in string literals."""
    if content.problems:
        raise ValueError("the content has problems")

    def rows(table, make):
        return array([make(id, table[id]) for id in sorted(table)])

    def block(id, b):
        return struct("Block", {"id": quote(id), "item": "true" if b["item"] else "false"})

    def machine(id, m):
        slots, energy, behaviour = m["slots"], m["energy"], m["behaviour"]
        sides = ("front", "back", "left", "right", "top", "bottom")
        return struct("Machine", {
            "id": quote(id),
            "in_room": "true" if m["place"] == "room" else "false",
            "slots": option(slots and struct("Slots", {"input": slots[0], "output": slots[1]})),
            "energy": option(energy and struct("Energy", {"capacity": energy[0], "per_tick": energy[1]})),
            "sides": struct("Sides", {s: "Side::" + m["sides"].get(s, "none").capitalize() for s in sides}),
            "behaviour": option(behaviour and quote(behaviour)),
        })

    def source(id, s):
        timed = s["work"] == "timed" and struct("Work::Timed", {"holds": s["holds"], "site": quote(s["site"])})
        return struct("Source", {
            "id": quote(id),
            "mount": quote(s["mount"]),
            "place": "Place::" + s["place"].capitalize(),
            "gives": struct("Stack", {"id": quote(s["gives"].id), "count": s["gives"].count}),
            "work": timed or "Work::Stroke",
            "period": s["period"],
            "hum": "Hum::" + s["hum"].capitalize(),
            "loud_period": struct("Fraction", dict(zip(("num", "den"), s["loud_period"]))),
            "min_distance": s["min_distance"],
            "needs": array([quote(n) for _, n in s["needs"]]),
        })

    def tool(id, t):
        bay, charge = t["bay"], t["charge"]
        return struct("Tool", {
            "id": quote(id),
            "cut_ticks": option(t["cut_ticks"]),
            "bay": option(bay and struct("BayCut", {
                "line": "BayLine::" + bay["line"].capitalize(),
                "block": option(bay["block"] and quote(bay["block"])),
                "ticks": bay["ticks"],
                "beats": bay["beats"],
            })),
            "charge": option(charge and struct("Charge", {k: charge[k] for k in ("ticks", "gain", "holds")})),
        })

    def power(id, p):
        value = {"make": p["per_tick"], "hold": p["capacity"]}.get(p["work"])
        field = {"make": "per_tick", "hold": "capacity"}.get(p["work"])
        work = "PowerWork::" + p["work"].capitalize()
        return struct("Power", {"id": quote(id), "medium": "Medium::" + p["medium"].capitalize(),
                                "work": struct(work, {field: value}) if field else work})

    return f"""\
//! Generated by `python scripts/content.py generate`. Do not edit or merge by hand; generate it again.
use super::definitions::*;

/// SHA-256 of all parsed JSON under `data/` and `definitions/`, with paths, except quests.
pub static FINGERPRINT: &str = "{content.fingerprint()}";

pub static BLOCKS: &[Block] = {rows(content.block, block)};

/// Items with a file of their own. A block's item is in `BLOCKS`.
pub static ITEMS: &[&str] = {rows(content.item, lambda id, _: quote(id))};

pub static MACHINES: &[Machine] = {rows(content.machine, machine)};

pub static SOURCES: &[Source] = {rows(content.source, source)};

pub static TOOLS: &[Tool] = {rows(content.tool, tool)};

pub static POWER: &[Power] = {rows(content.power, power)};

/// `None` only while there are no definitions.
pub static RULES: Option<Rules> = {option(content.rules and struct("Rules", content.rules))};
"""


# ----------------------------------------------------------------------- CLI

def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description="Check content files and generate their Rust tables.")
    parser.add_argument("--root", type=Path, help="content folder; default mods/underforge, which may not exist yet")
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("check", help="report every broken rule")
    make = commands.add_parser("generate", help="check, then write the Rust tables")
    make.add_argument("--check", action="store_true", help="write nothing; fail if the file is out of date")
    make.add_argument("--output", type=Path, help="default crates/content/src/generated.rs; required with --root")
    a = parser.parse_args(argv)
    if a.root and not a.root.is_dir():
        parser.error(f"{a.root} is not a folder")
    if a.command == "generate" and a.root and not a.output:
        parser.error("--root needs --output, so that the committed file is not replaced by mistake")
    # File names can hold characters that the console cannot show.
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(errors="backslashreplace")

    content = Content(read_files(a.root or CONTENT))
    for problem in content.problems:
        print(problem)
    if content.problems:
        print(f"content has errors: {len(content.problems)}", file=sys.stderr)
        return 1
    print("content is valid:", ", ".join(f"{kind} {len(getattr(content, kind))}" for kind in FOLDERS))
    if a.command == "check":
        return 0

    text, output = generate(content).encode(), a.output or GENERATED
    current = output.read_bytes().replace(b"\r\n", b"\n") if output.exists() else None
    if current == text:
        print(f"{output.name} is up to date")
    elif a.check:
        print(f"{output.name} is out of date; run: python scripts/content.py generate", file=sys.stderr)
        return 1
    else:
        output.write_bytes(text)
        print(f"wrote {output.name}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
