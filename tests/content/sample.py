"""A small valid content set for tests: every example on the format page, plus what those examples refer to.

It is not game content. The values that are not from the page mean nothing.
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))

BLOCK, ITEM, MENU = (f"data/underforge/horizon/{kind}" for kind in ("block", "item", "menu"))
RECIPE, LOOT = "data/underforge/recipe", "data/underforge/loot_table/blocks"
MACHINE, SOURCE, TOOL, RULES = "definitions/machine", "definitions/source", "definitions/tool", "definitions/rules.json"
POWER = "definitions/power"
ASSETS = "assets/underforge"
LANG = f"{ASSETS}/lang/en_us.json"


def page_examples() -> dict:
    """Each JSON block on the page that follows a line starting with its path."""
    page = (ROOT / "docs/api/content-format.md").read_text(encoding="utf-8")
    found = re.findall(r"^`((?:data|definitions)/[^`]+\.json)`[^\n]*\n\n```json\n(.*?)```", page, re.M | re.S)
    return {path: json.loads(text) for path, text in found}


def add_item(files, name, **fields):
    files[f"{ITEM}/{name}.json"] = {"template": "minecraft:stick", "max_stack_size": 64, **fields}
    add_look(files, "item", name)


def add_block(files, name, **fields):
    files[f"{BLOCK}/{name}.json"] = {"template": "minecraft:stone", **fields}
    add_look(files, "block", name, fields.get("item", True))


def add_look(files, kind, name, item=True):
    """The assets and loot table that V17 asks for."""
    model = f"underforge:{kind}/{name}"
    files[f"{ASSETS}/models/{kind}/{name}.json"] = {"parent": "minecraft:item/generated", "textures": {"layer0": model}}
    files[f"{ASSETS}/textures/{kind}/{name}.png"] = b""
    files[LANG][f"{kind}.underforge.{name}"] = name.replace("_", " ").capitalize()
    if item:
        files[f"{ASSETS}/items/{name}.json"] = {"model": {"type": "minecraft:model", "model": model}}
    if kind == "block":
        files[f"{ASSETS}/blockstates/{name}.json"] = {"variants": {"": {"model": model}}}
        if item:
            entry = {"type": "minecraft:item", "name": f"underforge:{name}"}
            files[f"{LOOT}/{name}.json"] = {"type": "minecraft:block", "pools": [{"rolls": 1, "entries": [entry]}]}


def recipe(result, inputs, station="hand", tier=1, count=1):
    stacks = [{"id": f"underforge:{name}", "count": n} for name, n in inputs.items()]
    return {"type": "underforge:work", "format": 1, "station": station, "tier": tier, "inputs": stacks,
            "result": {"id": f"underforge:{result}", "count": count}, "time": 200}


def sample() -> dict:
    """A new copy of the set: JSON files as objects, others as bytes."""
    files = {LANG: {f"tier.underforge.{n}": f"Tier {n}" for n in range(4)}}
    files |= page_examples()
    # The shipped bench has no slots; here it stands for machines that do.
    files[f"{MACHINE}/bench.json"]["slots"] = {"input": 3, "output": 1}
    files[f"{BLOCK}/bench.json"]["menu"] = "underforge:bench"
    files[f"{MENU}/bench.json"] = {"slots": 4, "inputs": [0, 1, 2], "results": [3]}
    for name in ("light", "bench"):
        add_look(files, "block", name)
    add_look(files, "item", "nap")
    for name in ("fibre", "grit", "tang", "lull"):
        add_item(files, name)
    for name in ("wedge", "shoe", "cord"):
        add_item(files, name, max_stack_size=1)
    for name in ("screen", "close_mesh", "treadle", "catch", "tie", "coil"):
        add_block(files, name)
    for name in ("reed", "heel", "brace"):
        add_block(files, name, item=False)
    files[f"{MACHINE}/heel.json"] = {"format": 1, "place": "room"}
    files[f"{SOURCE}/mesh_still.json"] = {
        "format": 1, "mount": "underforge:close_mesh", "gives": {"id": "underforge:lull"}, "work": "timed",
        "period": 1200, "holds": 8, "site": "screen", "hum": "still", "min_distance": 5}
    files[f"{RECIPE}/wedge.json"] = recipe("wedge", {"fibre": 3}, "underforge:heel", 0)
    files[f"{RECIPE}/screen.json"] = recipe("screen", {"fibre": 6, "grit": 6})
    files[f"{RECIPE}/treadle.json"] = recipe("treadle", {"fibre": 10, "grit": 14})
    files[f"{RECIPE}/bench.json"] = recipe("bench", {"fibre": 12, "grit": 12})
    files[f"{RECIPE}/light.json"] = recipe("light", {"fibre": 1, "grit": 1})
    files[f"{RECIPE}/brace.json"] = recipe("brace", {"fibre": 4, "grit": 4}, "anchor")
    return files


def encode(files: dict) -> dict[str, bytes]:
    return {path: v if isinstance(v, bytes) else json.dumps(v).encode() for path, v in files.items()}


def write(root: Path, files: dict):
    for path, data in encode(files).items():
        (root / path).parent.mkdir(parents=True, exist_ok=True)
        (root / path).write_bytes(data)
