"""Compile the native adapter's unit tests and FakeHost fixtures outside the package."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

from stage_native import stage


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sdk", type=Path, help="existing pinned .horizon/sdk/api folder")
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    with tempfile.TemporaryDirectory(prefix="underforge-adapter-") as directory:
        project = Path(directory).resolve() / "underforge"
        stage(root, project)
        if args.sdk is None:
            subprocess.run(["cargo", "horizon-mod", "check"], cwd=project, check=True)
            sdk = project / ".horizon/sdk/api"
        else:
            sdk = args.sdk.resolve(strict=True)
        dependency = sdk / "crates/horizon-mod-api"
        if not (dependency / "Cargo.toml").is_file():
            parser.error("expected a Horizon SDK api directory")
        # Enable testing only in this temporary crate, never in the release tree.
        manifest = project / "Cargo.toml"
        path = json.dumps(dependency.as_posix(), ensure_ascii=False)
        text = manifest.read_text(encoding="utf-8").replace(
            '".horizon/sdk/api/crates/horizon-mod-api"', path
        )
        text += ('\n[dev-dependencies]\nhorizon-mod-api = { path = ' + path
                 + ', features = ["testing"] }\n')
        manifest.write_text(text, encoding="utf-8")
        (project / "tests").mkdir()
        for test in ("authority.rs", "bays.rs", "chain.rs", "machinery.rs", "power.rs"):
            shutil.copyfile(root / "tests/native" / test, project / "tests" / test)
        shutil.copytree(root / "tests/content/recipes", project / "tests/recipes")
        subprocess.run(["cargo", "test", "--lib", "--tests"], cwd=project, check=True)


if __name__ == "__main__":
    main()
