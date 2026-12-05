"""Run the product and independently owned infrastructure unit tests."""
from pathlib import Path
import subprocess
import sys

import yaml

ROOT = Path(__file__).resolve().parents[4]


def test_directories(root: Path) -> list[Path]:
    """Resolve each declared Python module and the retained product test suite."""
    directories = [root / "tests"]
    for module in sorted((root / "modules").iterdir()):
        if not module.is_dir():
            continue
        config = yaml.safe_load((module / "ci.yml").read_text(encoding="utf-8"))
        if config["schema"] != 1 or config["id"] != module.name or config["kind"] != "python":
            raise ValueError(f"Invalid module declaration: {module}")
        directory = module / "tests"
        if not (module / "pyproject.toml").is_file() or not (module / "src").is_dir():
            raise ValueError(f"Incomplete module: {module}")
        if not any(directory.glob("test_*.py")):
            raise ValueError(f"Missing module tests: {module}")
        directories.append(directory)
    return directories


def main() -> None:
    """Use normal unittest discovery for each owner; any failure fails CI."""
    for directory in test_directories(ROOT):
        print(f"=== Python tests: {directory.relative_to(ROOT).as_posix()} ===", flush=True)
        subprocess.run(
            [sys.executable, "-m", "unittest", "discover", "-s", str(directory), "-p", "test_*.py"],
            cwd=ROOT, check=True,
        )


if __name__ == "__main__":
    main()
