"""Compiles and formats generated tables. Skipped without Rust, unless UNDERFORGE_REQUIRE_RUST is set, as it is in CI."""
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

from sample import ITEM, MACHINE, MENU, POWER, RECIPE, ROOT, RULES, SOURCE, TOOL, add_block, add_item, encode, sample

import content

LONG = "a" * 64


def run(*command):
    # In the repository, so that rustup picks the pinned toolchain.
    return subprocess.run(command, cwd=ROOT, capture_output=True, text=True, encoding="utf-8")


def generated(files):
    checked = content.Content(encode(files))
    assert not checked.problems, checked.problems
    return content.generate(checked)


def with_type():
    """The sample with `type`, a Rust keyword, as every kind of name."""
    files = sample()
    add_block(files, "type")
    files[f"{MACHINE}/type.json"] = {"format": 1}
    files[f"{SOURCE}/type.json"] = {"format": 1, "mount": "underforge:type", "gives": {"id": "underforge:type"},
                                    "work": "timed", "period": 2, "holds": 1, "site": "type"}
    add_item(files, "match")
    files[f"{TOOL}/match.json"] = {"format": 1}
    return files


def shapes():
    """Tables of 0, 1 and more rows with the shortest and longest values, for rustfmt's layout."""
    yield "empty", {}
    yield "sample", sample()
    yield "type", with_type()
    one = sample()
    for file in (f"{MACHINE}/heel.json", f"{RECIPE}/wedge.json", f"{SOURCE}/reed.json", f"{SOURCE}/mesh_loud.json",
                 f"{SOURCE}/mesh_still.json"):
        del one[file]
    yield "one row", one
    for names in (["a"], ["a", "b", "c"], ["a", "b", "c", "dddd"], ["a", "b", "c", "ddddd"], ["a", "b", "c", "dddddd"],
                  ["a" * 47], ["a" * 48], ["a" * 49], [LONG], [LONG, "b"]):
        files = sample()
        for name in names:
            if f"{ITEM}/{name}.json" not in files:
                add_item(files, name)
        source = files[f"{SOURCE}/screen.json"]
        source |= {"needs": [f"underforge:{name}" for name in names], "site": "s" * 120, "period": 1728000}
        source["loud_period"] = {"num": 100, "den": 100}
        yield f"needs {names}", files
    big = sample()
    big[f"{MACHINE}/bench.json"] |= {"energy": {"capacity": 2147483647, "per_tick": 107374182},
                                     "sides": {"front": "energy", "top": "input", "bottom": "output"}}
    big[f"{MENU}/bench.json"]["data_slots"] = 4
    big[f"{SOURCE}/screen.json"] |= {"holds": 1024, "min_distance": 1024, "loud_period": {"num": 1, "den": 1}}
    big[f"{SOURCE}/screen.json"]["gives"]["count"] = 64
    big[RULES] = {"format": 1, "cut_bare": 72000, "site_radius": 64, "site_full": 1, "hum_radius": 64, "hum_time": 72000, "bay_reach": 64}
    big[f"{POWER}/catch.json"]["per_tick"] = 1000000
    big[f"{POWER}/coil.json"]["capacity"] = 2147483647
    yield "largest values", big


class Rust(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        for tool in ("rustc", "rustfmt"):
            try:
                found = run(tool, "--version")
                missing = found.stderr if found.returncode else None
            except OSError as e:
                missing = str(e)
            if missing:
                if os.environ.get("UNDERFORGE_REQUIRE_RUST"):
                    raise AssertionError(f"{tool} is required here: {missing}")
                raise unittest.SkipTest(f"{tool} does not run, so generated Rust was NOT compiled")

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)

    def build(self, text, main):
        """Compiles the crate's sources as a module, the way the native mod is staged, and runs `main`."""
        module = self.folder / "content"
        module.mkdir()
        source = ROOT / "crates/content/src"
        for file in source.glob("*.rs"):
            (module / ("mod.rs" if file.name == "lib.rs" else file.name)).write_bytes(file.read_bytes())
        (module / "generated.rs").write_text(text, encoding="utf-8")
        (self.folder / "main.rs").write_text(
            "#![allow(dead_code, unused_imports)]\nmod content;\nuse content::{definitions::*, generated::*};\nfn main() {\n" + main + "}\n")
        program = self.folder / "main.exe"
        built = run("rustc", "--edition", "2024", "-D", "warnings", "-o", str(program), str(self.folder / "main.rs"))
        self.assertEqual(built.returncode, 0, built.stderr)
        ran = run(str(program))
        self.assertEqual(ran.returncode, 0, ran.stderr)

    def test_values_and_keyword_ids(self):
        self.build(generated(with_type()), """
            assert_eq!(ITEMS, ["underforge:cord", "underforge:fibre", "underforge:grit", "underforge:lull", "underforge:match",
                "underforge:nap", "underforge:shoe", "underforge:tang", "underforge:wedge"]);
            assert_eq!(BLOCKS[0], Block { id: "underforge:bench", item: true });
            assert_eq!(BLOCKS[1], Block { id: "underforge:brace", item: false });
            assert_eq!(BLOCKS.len(), 12);
            let ids: Vec<_> = MACHINES.iter().map(|m| m.id).collect();
            assert_eq!(ids, ["underforge:bench", "underforge:heel", "underforge:type"]);
            assert_eq!(MACHINES[0].slots, Some(Slots { input: 3, output: 1 }));
            assert!(!MACHINES[0].in_room && MACHINES[1].in_room && MACHINES[1].slots.is_none());
            assert!(MACHINES[0].energy.is_none() && MACHINES[0].behaviour.is_none());
            assert_eq!(MACHINES[0].sides.front, Side::None);
            assert_eq!(SOURCES.len(), 5);
            assert_eq!(SOURCES[0], Source {
                id: "underforge:mesh_loud",
                mount: "underforge:close_mesh",
                place: Place::Face,
                gives: Stack { id: "underforge:tang", count: 1 },
                work: Work::Timed { holds: 8, site: "screen" },
                period: 1200,
                hum: Hum::Loud,
                loud_period: Fraction { num: 1, den: 1 },
                min_distance: 5,
                needs: &["underforge:treadle"],
            });
            assert_eq!((SOURCES[2].id, SOURCES[2].work, SOURCES[2].place), ("underforge:reed", Work::Stroke, Place::Room));
            assert_eq!(SOURCES[3].loud_period, Fraction { num: 1, den: 2 });
            assert_eq!((SOURCES[4].id, SOURCES[4].mount), ("underforge:type", "underforge:type"));
            assert_eq!(SOURCES[4].work, Work::Timed { holds: 1, site: "type" });
            assert_eq!(TOOLS, [
                Tool { id: "underforge:cord", cut_ticks: None,
                    bay: Some(BayCut { line: BayLine::Strip, block: None, ticks: 0, beats: 1 }),
                    charge: Some(Charge { ticks: 80, gain: 3, holds: 6 }) },
                Tool { id: "underforge:match", cut_ticks: None, bay: None, charge: None },
                Tool { id: "underforge:shoe", cut_ticks: None,
                    bay: Some(BayCut { line: BayLine::Row, block: Some("underforge:treadle"), ticks: 80, beats: 0 }), charge: None },
                Tool { id: "underforge:wedge", cut_ticks: Some(80), bay: None, charge: None },
            ]);
            assert_eq!(POWER, [
                Power { id: "underforge:catch", medium: Medium::Power, work: PowerWork::Make { per_tick: 2 } },
                Power { id: "underforge:coil", medium: Medium::Power, work: PowerWork::Hold { capacity: 24000 } },
                Power { id: "underforge:tie", medium: Medium::Power, work: PowerWork::Carry },
            ]);
            assert_eq!(RULES, Some(Rules { cut_bare: 400, site_radius: 4, site_full: 2, hum_radius: 8, hum_time: 2400, bay_reach: 6 }));
            assert_eq!(FINGERPRINT.len(), 64);
        """)

    def test_largest_values_fit_their_types(self):
        self.build(generated(dict(shapes())["largest values"]), """
            assert_eq!(MACHINES[0].energy, Some(Energy { capacity: 2147483647, per_tick: 107374182 }));
            assert_eq!((MACHINES[0].sides.front, MACHINES[0].sides.top), (Side::Energy, Side::Input));
            assert_eq!((MACHINES[0].sides.bottom, MACHINES[0].sides.back), (Side::Output, Side::None));
        """)

    def test_empty(self):
        self.build(generated({}), "assert!(BLOCKS.is_empty() && ITEMS.is_empty() && MACHINES.is_empty() && SOURCES.is_empty() && TOOLS.is_empty() && RULES.is_none());")

    def test_rustfmt_changes_nothing(self):
        for name, files in shapes():
            with self.subTest(name):
                file = self.folder / "generated.rs"
                file.write_text(generated(files), encoding="utf-8", newline="\n")
                done = run("rustfmt", "--edition", "2024", "--check", str(file))
                self.assertEqual(done.returncode, 0, done.stdout + done.stderr)


if __name__ == "__main__":
    unittest.main()
