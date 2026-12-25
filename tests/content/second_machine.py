"""A second machine made of files alone, laid over the shipped content. It is test data and never ships.

    python tests/content/second_machine.py FOLDER    stage a mod with it into a new folder

tests/game/scenarios/second-machine.json runs that mod in the game.
"""
import json
import shutil
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))

import content  # noqa: E402
import stage_native  # noqa: E402

FILES = Path(__file__).resolve().parent / "second_machine"


def overlaid() -> dict[str, bytes]:
    """The shipped content with the files of the machine. Only the names are merged into a file that exists."""
    shipped, added = content.read_files(content.CONTENT), content.read_files(FILES)
    names = json.loads(shipped[content.LANG]) | json.loads(added[content.LANG])
    same = set(shipped) & set(added) - {content.LANG}
    assert not same, same
    return shipped | added | {content.LANG: json.dumps(names).encode()}


def stage(folder: Path):
    """Repeats what a contributor does: add the files, generate the tables, stage. No line of Rust is written."""
    files = overlaid()
    with tempfile.TemporaryDirectory() as temporary:
        root = Path(temporary).resolve()
        for name in ("crates", "mods"):
            shutil.copytree(ROOT / name, root / name)
        for name, data in files.items():
            target = root / "mods/underforge" / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
        tables = root / "crates/content/src/generated.rs"
        tables.write_text(content.generate(content.Content(files)), encoding="utf-8", newline="\n")
        stage_native.stage(root, folder)


if __name__ == "__main__":
    stage(Path(sys.argv[1]))
