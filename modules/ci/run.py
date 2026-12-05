"""Run repository tooling directly from its checkout, including in consumers."""
import os
from pathlib import Path
import sys

MODULES = Path(__file__).resolve().parents[1]
SOURCE_PATHS = [str(MODULES / name / "src") for name in (
    "ci", "build", "verification", "release",
)]
sys.path[:0] = SOURCE_PATHS
os.environ["PYTHONPATH"] = os.pathsep.join(
    SOURCE_PATHS + ([os.environ["PYTHONPATH"]] if os.environ.get("PYTHONPATH") else [])
)

from buildctl.__main__ import main  # noqa: E402

if __name__ == "__main__":
    raise SystemExit(main())
