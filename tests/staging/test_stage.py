"""Verify the shipped source tree without downloading an SDK."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

from scripts.stage_native import FILES, stage


ROOT = Path(__file__).resolve().parents[2]


class StageTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.base = Path(temporary.name).resolve()
        self.root = self.base / "workspace"
        self.out = self.base / "output"
        for name in FILES:
            dest = self.root / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, dest)
        self.entry = self.root / "mods/underforge/src/lib.rs"

    def reject(self):
        with self.assertRaises((ValueError, OSError)):
            stage(self.root, self.out)
        self.assertFalse(self.out.exists())

    def test_repeat_and_compile(self):
        (self.root / "Cargo.lock").write_text("workspace only")
        data = self.root / "mods/underforge/definitions"
        data.mkdir()
        (data / "test.json").write_text("{}")
        other = self.base / "second"
        expected = {target: (self.root / source).read_bytes() for source, target in FILES.items()}
        self.assertEqual(len(expected), 29)
        for out in (self.out, other):
            stage(self.root, out)
            self.assertEqual(expected, {
                p.relative_to(out).as_posix(): p.read_bytes()
                for p in out.rglob("*") if p.is_file()
            })
        with self.assertRaises(ValueError):
            stage(self.root, self.out)
        # Exercise the staged module layout independently of the Horizon SDK.
        probe = self.out / "src/probe.rs"
        probe.write_text('pub mod content; pub mod expansion; pub mod machines; pub mod modcore; pub mod networks; pub mod quests; pub mod terrain;\nfn main() { assert!(modcore::Name::new("probe").is_ok()); assert!(networks::Graph::new().component(0).is_err()); assert!(quests::Catalog::generated().is_ok()); }\n')
        exe = self.base / ("probe.exe" if os.name == "nt" else "probe")
        subprocess.run(["rustc", "--edition=2024", "-Dwarnings", probe, "-o", exe], check=True)
        subprocess.run([exe], check=True)

    def test_missing_dependency(self):
        (self.root / "crates/modcore/src/id.rs").unlink()
        self.reject()

    def test_resources_preserve_paths_and_bytes(self):
        names = ["data/underforge/recipe/a.json", "assets/underforge/textures/block/a.png",
                 "assets/underforge/lang/en_us.json"]
        for name in names:
            path = self.root / "mods/underforge" / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(b"{}\r\n" if name.endswith(".json") else b"\x89PNG\r\n\x1a\n")
        stage(self.root, self.out)
        for name in names:
            self.assertEqual((self.out / name).read_bytes(),
                             (self.root / "mods/underforge" / name).read_bytes())

    def test_disallowed_resources(self):
        for name in ["assets/minecraft/a.json", "data/underforge/a.jar", "assets/underforge/.hidden/a.json"]:
            with self.subTest(name=name):
                path = self.root / "mods/underforge" / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b"{}")
                self.reject()
                path.unlink()

    def test_world_type_tag_is_the_only_vanilla_resource(self):
        folder = self.root / "mods/underforge/data/minecraft/tags/worldgen/world_preset"
        folder.mkdir(parents=True)
        (folder / "normal.json").write_bytes(b"{}")
        stage(self.root, self.out)
        self.assertTrue((self.out / "data/minecraft/tags/worldgen/world_preset/normal.json").is_file())
        shutil.rmtree(self.out)
        (folder / "extended.json").write_bytes(b"{}")
        self.reject()

    def test_workspace_sources(self):
        stage(ROOT, self.out)
        self.assertEqual(
            (self.out / "src/modcore/mod.rs").read_bytes(),
            (ROOT / "crates/modcore/src/lib.rs").read_bytes(),
        )

    def test_manifest_pin(self):
        path = self.root / "mods/underforge/horizon-mod.toml"
        path.write_bytes(path.read_bytes().replace(b"ee172b7", b"0000000"))
        self.reject()

    def test_extra_file(self):
        self.entry.with_name("unexpected.jar").write_bytes(b"")
        self.reject()

    def test_dependency_changes_route(self):
        manifest = self.root / "mods/underforge/Cargo.toml"
        with manifest.open("a") as output:
            output.write('extra = { path = "../extra" }\n')
        self.reject()

    def test_invalid_module(self):
        original = self.entry.read_bytes()
        for suffix in [b'mod modcore;', b'#[path="../outside.rs"] mod outside;', b'include!("../../a");']:
            with self.subTest(suffix=suffix):
                self.entry.write_bytes(original + suffix)
                self.reject()

    def test_destination_escape(self):
        for out in [self.root / "inside", self.root / ".." / "outside"]:
            with self.assertRaises(ValueError):
                stage(self.root, out)

    def test_hard_link(self):
        os.link(self.entry, self.base / "alias")
        self.reject()

    def test_linked_source_directory(self):
        real = self.base / "real"
        self.entry.parent.rename(real)
        try:
            self.entry.parent.symlink_to(real, target_is_directory=True)
        except OSError as exc:
            self.skipTest(str(exc))
        self.reject()
