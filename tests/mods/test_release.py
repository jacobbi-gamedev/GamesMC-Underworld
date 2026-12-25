"""Verify package contents against a temporary project without running Horizon."""
from pathlib import Path
import tempfile
import unittest
import warnings
from zipfile import ZIP_DEFLATED, ZipFile

from scripts.package_release import verify


class ReleaseVerification(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.project = Path(temp.name) / "underforge"
        self.archive = Path(temp.name) / "underforge.hmod"
        self.files = {
            "horizon-mod.toml": b'id = "underforge"\n',
            "src/lib.rs": b"pub mod content;\r\n",
            "assets/sample.bin": b"\x00\xff\x04",
            "assets/empty": b"",
            "assets/target/icon": b"nested target",
            "assets/.horizon/icon": b"nested horizon",
        }
        self.excluded = {
            "target/debug/object": b"build output",
            ".horizon/sdk/Cargo.toml": b"local SDK",
        }
        for name, data in (self.files | self.excluded).items():
            path = self.project / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)

    def write_archive(self, entries):
        with ZipFile(self.archive, "w", compression=ZIP_DEFLATED) as package:
            for name, data in entries:
                package.writestr(name, data)

    def test_exact_files_in_any_order_without_local_build_directories(self):
        self.write_archive(reversed(self.files.items()))
        self.assertIsNone(verify(self.project, self.archive))

    def test_optional_generated_metadata_at_root(self):
        self.write_archive([*self.files.items(), ("uses.json", b"{}")])
        self.assertIsNone(verify(self.project, self.archive))

    def test_every_project_file_is_required_even_empty_and_nested_files(self):
        for name in self.files:
            with self.subTest(missing=name):
                entries = self.files.copy()
                del entries[name]
                self.write_archive(entries.items())
                with self.assertRaises(ValueError):
                    verify(self.project, self.archive)

    def test_contents_must_match_byte_for_byte(self):
        for name, changed in [
            ("assets/sample.bin", b"\x00\xfe\x04"),
            ("src/lib.rs", b"pub mod content;\n"),
            ("assets/empty", b"\x00"),
        ]:
            with self.subTest(changed=name):
                self.write_archive((self.files | {name: changed}).items())
                with self.assertRaises(ValueError):
                    verify(self.project, self.archive)

    def test_reject_unexpected_files_including_local_build_outputs(self):
        unexpected = {
            **self.excluded,
            "assets/uses.json": b"{}",
            "../escape": b"",
            "extra.txt": b"",
        }
        for name, data in unexpected.items():
            with self.subTest(extra=name):
                self.write_archive([*self.files.items(), (name, data)])
                with self.assertRaises(ValueError):
                    verify(self.project, self.archive)

    def test_reject_duplicates_even_when_last_entry_matches(self):
        for name, data in [("src/lib.rs", self.files["src/lib.rs"]), ("uses.json", b"{}")]:
            for first in [data, b"different"]:
                with self.subTest(name=name, first=first):
                    entries = self.files | {name: data}
                    with warnings.catch_warnings():
                        warnings.filterwarnings("ignore", "Duplicate name:", UserWarning)
                        self.write_archive([(name, first), *entries.items()])
                    with self.assertRaises(ValueError):
                        verify(self.project, self.archive)
