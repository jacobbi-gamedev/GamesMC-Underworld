"""Build the playable native source package using the pinned Horizon CLI."""
from pathlib import Path
import shutil
import subprocess
import tempfile
import zipfile

if __package__:
    from . import stage_native
else:
    import stage_native


def verify(project: Path, archive: Path) -> None:
    """Only staged inputs and Horizon's generated compatibility table may ship."""
    expected = {
        file.relative_to(project).as_posix(): file
        for entry in project.iterdir()
        if entry.name not in {".horizon", "target"}
        for file in (entry.rglob("*") if entry.is_dir() else [entry])
        if file.is_file()
    }
    with zipfile.ZipFile(archive) as package:
        names = package.namelist()
        if len(set(names)) != len(names) or set(names) - {"uses.json"} != expected.keys():
            raise ValueError("unexpected, missing or duplicate package entries")
        for name, file in expected.items():
            if package.read(name) != file.read_bytes():
                raise ValueError(f"package changed staged file: {name}")


def build(root: Path, destination: Path) -> None:
    with tempfile.TemporaryDirectory(prefix="uf-release-") as tmp:
        project = Path(tmp).resolve() / "underforge"
        stage_native.stage(root, project)
        archive = project / "target/horizon-mod/underforge.hmod"
        subprocess.run(["cargo", "horizon-mod", "build"], cwd=project, check=True)
        subprocess.run(["cargo", "horizon-mod", "check", archive], cwd=project, check=True)
        verify(project, archive)
        destination.mkdir()
        shutil.copyfile(archive, destination / archive.name)


if __name__ == "__main__":
    build(Path(__file__).resolve().parents[1], Path("dist"))
