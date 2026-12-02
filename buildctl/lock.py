"""Cargo lock policy. All package pins are supplied by build.yml."""
import base64
import hashlib
from pathlib import Path
import shutil
import tomllib


def prepare(root: Path, config: dict, output: Path, command) -> str:
    path = root / config["path"]
    bootstrap = not path.exists()
    if bootstrap:
        if not config.get("bootstrap", False):
            raise ValueError("Missing committed lock; explicit maintenance required")
        command("lock-bootstrap", ["cargo", "generate-lockfile"])
        for name, pin in config["pins"].items():
            for version in sorted(versions(path, name) - {pin}):
                command("lock-align", ["cargo", "update", "-p", f"{name}@{version}", "--precise", pin])
    for name, pin in config["pins"].items():
        if versions(path, name) != {pin}:
            raise ValueError(f"{name}: incompatible resolved version; expected {pin}")
    shutil.copyfile(path, output / path.name)
    if bootstrap:
        # Temporary bootstrap evidence, removed once the verified lock is committed.
        encoded = base64.b64encode(path.read_bytes()).decode("ascii")
        for index in range(0, len(encoded), 1500):
            print("LOCK_CHUNK:" + encoded[index:index + 1500], flush=True)
    return hashlib.sha256(path.read_bytes()).hexdigest()


def versions(path: Path, name: str) -> set[str]:
    packages = tomllib.loads(path.read_text(encoding="utf-8"))["package"]
    return {package["version"] for package in packages if package["name"] == name}
