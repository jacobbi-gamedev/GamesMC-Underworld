#!/usr/bin/env python3
"""Stage Underforge's reviewed native sources outside the Cargo workspace."""
from __future__ import annotations

import argparse
from pathlib import Path
import re
import stat


# The map is the entire native source set. Never follow a dependency from a
# manifest, a Rust path attribute or a recursively copied source directory.
FILES = {
    "mods/underforge/Cargo.toml": "Cargo.toml",
    "mods/underforge/horizon-mod.toml": "horizon-mod.toml",
    "mods/underforge/src/lib.rs": "src/lib.rs",
    "mods/underforge/src/bays.rs": "src/bays.rs",
    "mods/underforge/src/gather.rs": "src/gather.rs",
    "mods/underforge/src/work.rs": "src/work.rs",
    "mods/underforge/src/start.rs": "src/start.rs",
    "mods/underforge/src/power.rs": "src/power.rs",
    "mods/underforge/src/machinery.rs": "src/machinery.rs",
    "mods/underforge/src/machine_ui.rs": "src/machine_ui.rs",
    "mods/underforge/src/questbook_ui.rs": "src/questbook_ui.rs",
    "mods/underforge/src/questbook_server.rs": "src/questbook_server.rs",
    "crates/quests/src/lib.rs": "src/quests/mod.rs",
    "crates/quests/src/generated.rs": "src/quests/generated.rs",
    "crates/modcore/src/lib.rs": "src/modcore/mod.rs",
    "crates/modcore/src/id.rs": "src/modcore/id.rs",
    "crates/modcore/src/registry.rs": "src/modcore/registry.rs",
    "crates/content/src/lib.rs": "src/content/mod.rs",
    "crates/content/src/definitions.rs": "src/content/definitions.rs",
    "crates/content/src/generated.rs": "src/content/generated.rs",
    "crates/content/src/loader.rs": "src/content/loader.rs",
    "crates/content/src/recipe.rs": "src/content/recipe.rs",
    "crates/content/src/yields.rs": "src/content/yields.rs",
    "crates/networks/src/lib.rs": "src/networks/mod.rs",
    "crates/networks/src/grid.rs": "src/networks/grid.rs",
    "crates/machines/src/lib.rs": "src/machines/mod.rs",
    "crates/expansion/src/lib.rs": "src/expansion/mod.rs",
    "crates/expansion/src/ledger.rs": "src/expansion/ledger.rs",
    "crates/terrain/src/lib.rs": "src/terrain/mod.rs",
}
RESOURCES = {"data": {".json"}, "assets": {".json", ".png"}}
# The one resource outside our namespace: it adds our world type to the game's list.
WORLD_TYPES = Path("data/minecraft/tags/worldgen/world_preset/normal.json")

# Require the reviewed templates verbatim apart from line endings. This also
# rejects extra dependency tables, build targets and workspace inheritance
# without interpreting TOML on Python 3.10.
CARGO = """[package]
name = "mod-underforge"
version = "0.1.0"
edition = "2024"

[dependencies]
horizon-mod-api = { path = ".horizon/sdk/api/crates/horizon-mod-api" }
"""

MANIFEST = """id = "underforge"
name = "GamesMC Underforge"
version = "0.1.0"
api = "0.2"
side = "both"
capabilities = ["registries"]

[native]
game = "26.4.1"
horizon = "ee172b7b26ebc080a62d0914363e5e3c4de68c84"
mixins = "4b21053b491513f3991272cca1898e39889de06c"
"""


def _checked(path: Path) -> Path:
    """Inspect each ancestor before following it, including Windows junctions."""
    if ".." in path.parts:
        raise ValueError(f"parent traversal is not allowed: {path}")
    path = path.absolute()
    for part in (*reversed(path.parents), path):
        info = part.lstat()
        if stat.S_ISLNK(info.st_mode) or (
            getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT
        ):
            raise ValueError(f"linked path is not allowed: {part}")
    return path.resolve(strict=True)


def _validate(target: str, data: bytes) -> None:
    text = data.decode("utf-8").replace("\r\n", "\n")
    if target == "Cargo.toml":
        if text != CARGO:
            raise ValueError("Cargo.toml must contain only the approved SDK template")
    elif target == "horizon-mod.toml":
        if text != MANIFEST:
            raise ValueError("horizon-mod.toml does not match the pinned native manifest")
    else:
        # A layout check for our sources. The compiler still validates Rust.
        if re.search(r"\binclude(?:_bytes|_str)?\s*!|\bpath\s*=", text):
            raise ValueError(f"external source paths are not allowed in {target}")
        expected = {
            "src/lib.rs": ["bays", "content", "expansion", "gather", "machine_ui", "machinery", "machines", "modcore", "networks",
                           "power", "questbook_server", "questbook_ui", "quests", "start", "terrain", "work"],
            "src/expansion/mod.rs": ["ledger"],
            "src/quests/mod.rs": ["generated"],
            "src/modcore/mod.rs": ["id", "registry"],
            "src/networks/mod.rs": ["grid"],
            "src/content/mod.rs": ["definitions", "generated", "loader", "recipe", "yields"],
        }
        modules = re.findall(r"\bmod\s+(\w+)\s*;", text)
        if sorted(modules) != expected.get(target, []):
            raise ValueError(f"missing, duplicate or unexpected module in {target}")


def _resources(directory: Path, package: dict[str, bytes]) -> None:
    """Keep resource paths relative to the mod. Never descend through links."""
    extensions = RESOURCES[directory.name]
    pending = [directory]
    while pending:
        entry = pending.pop()
        path = _checked(entry)
        info = path.stat()
        relative = entry.relative_to(directory.parent)
        if not path.is_relative_to(directory) or (
            len(relative.parts) > 1 and relative.parts[1] != "underforge"
            and relative not in (WORLD_TYPES, *WORLD_TYPES.parents)
        ):
            raise ValueError(f"resource outside the project namespace: {entry}")
        if (
            entry.name.startswith(".")
            or entry.name.endswith((".", " "))
            or "\\" in entry.name
            or ":" in entry.name
            or getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_HIDDEN
        ):
            raise ValueError(f"hidden or unsafe resource path: {entry}")
        if stat.S_ISDIR(info.st_mode):
            pending.extend(path.iterdir())
        elif (
            len(relative.parts) >= 3
            and stat.S_ISREG(info.st_mode)
            and info.st_nlink == 1
            and entry.suffix in extensions
        ):
            package[relative.as_posix()] = path.read_bytes()
        else:
            raise ValueError(f"unexpected resource file: {entry}")


def stage(root: Path, destination: Path) -> None:
    """Validate all inputs, then write their exact bytes into a fresh directory.

    Run on a stable checkout with a private, existing destination parent.
    """
    root = _checked(root)
    if not destination.name or destination.name == "..":
        raise ValueError("expected a new destination directory")
    destination = _checked(destination.parent) / destination.name
    if destination.is_relative_to(root):
        raise ValueError("destination must be outside the workspace")
    if destination.exists() or destination.is_symlink():
        raise ValueError(f"destination already exists: {destination}")

    package: dict[str, bytes] = {}
    expected: dict[Path, set[str]] = {}
    for source, target in FILES.items():
        path = _checked(root / source)
        info = path.stat()
        if not path.is_relative_to(root) or not stat.S_ISREG(info.st_mode) or info.st_nlink != 1:
            raise ValueError(f"expected a regular, unlinked workspace file: {source}")
        if target in package:
            raise ValueError(f"duplicate module destination: {target}")
        data = path.read_bytes()
        _validate(target, data)
        package[target] = data
        expected.setdefault(path.parent, set()).add(path.name)
    # ADR 0011 ships definitions as generated Rust. Only data and assets
    # are copied verbatim. Never traverse the definitions directory.
    adapter = root / "mods/underforge"
    expected[adapter].update(("src", "definitions", *RESOURCES))
    for directory, allowed in expected.items():
        for entry in directory.iterdir():
            if entry.name not in allowed:
                raise ValueError(f"unexpected native staging input: {entry}")
            if directory == adapter and entry.name in RESOURCES:
                _resources(entry, package)

    destination.mkdir()
    for target, data in package.items():
        (destination / target).parent.mkdir(parents=True, exist_ok=True)
        with (destination / target).open("xb") as output:
            output.write(data)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path, help="new directory outside the workspace")
    args = parser.parse_args()
    try:
        stage(Path(__file__).absolute().parents[1], args.destination)
    except (OSError, ValueError) as error:
        parser.exit(1, f"error: {error}\n")


if __name__ == "__main__":
    main()
