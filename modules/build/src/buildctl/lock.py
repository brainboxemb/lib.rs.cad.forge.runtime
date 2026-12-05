"""Cargo lock policy. All package pins are supplied by ci.yml."""

import hashlib
import shutil
import tomllib
from collections.abc import Callable
from pathlib import Path


def prepare(
    root: Path, config: dict, output: Path, command: Callable[[str, list[str]], None]
) -> str:
    """Verify committed Cargo pins and copy the lock into build evidence."""
    path = root / config["path"]
    bootstrap = not path.exists()
    if bootstrap:
        if not config.get("bootstrap", False):
            raise ValueError("Missing committed lock; explicit maintenance required")
        command("lock-bootstrap", ["cargo", "generate-lockfile"])
        for name, pin in config["pins"].items():
            for version in sorted(versions(path, name) - {pin}):
                command(
                    "lock-align",
                    ["cargo", "update", "-p", f"{name}@{version}", "--precise", pin],
                )
    for name, pin in config["pins"].items():
        if versions(path, name) != {pin}:
            raise ValueError(f"{name}: incompatible resolved version; expected {pin}")
    shutil.copyfile(path, output / path.name)
    return hashlib.sha256(path.read_bytes()).hexdigest()


def versions(path: Path, name: str) -> set[str]:
    """Return all resolved versions of a named package in a Cargo lock."""
    packages = tomllib.loads(path.read_text(encoding="utf-8"))["package"]
    return {package["version"] for package in packages if package["name"] == name}
