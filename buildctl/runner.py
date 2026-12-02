"""Run planned actions with evidence, without workflow-specific logic."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time
import tomllib

from .sources import prepare


class Runner:
    def __init__(self, root: Path, config: dict, plan: dict):
        self.root, self.config, self.plan = root, config, plan
        self.output = root / "build"
        self.output.mkdir(exist_ok=True)
        self.report = {"plan": plan, "actions": [], "result": "failed"}

    def run(self) -> int:
        try:
            for name in self.plan["actions"]:
                started = time.monotonic()
                entry = {"name": name, "result": "failed"}
                self.report["actions"].append(entry)
                print(f"=== {name} ===", flush=True)
                try:
                    action = self.config["actions"][name]
                    if "command" in action:
                        self.command(name, action["command"])
                    elif action["handler"] == "lock":
                        self.lock()
                    elif action["handler"] == "sources":
                        prepare(self.root, self.config["sources"], self.output / "sources.json")
                    else:
                        raise ValueError("Unsupported handler")
                    entry["result"] = "passed"
                finally:
                    entry["seconds"] = round(time.monotonic() - started, 3)
                    self.write_report()
            self.report["result"] = "passed"
            return 0
        except Exception as error:
            self.report["error"] = str(error)
            print(error, flush=True)
            return 1
        finally:
            self.write_report()

    def lock(self) -> None:
        path = self.root / "Cargo.lock"
        # Bootstrap once, export exact resolution for commit; subsequent runs must be locked.
        if not path.exists():
            self.command("lock-bootstrap", ["cargo", "generate-lockfile"])
            packages = tomllib.loads(path.read_text(encoding="utf-8"))["package"]
            versions = {p["version"] for p in packages if p["name"] == "malachite-bigint"}
            for version in sorted(versions - {"0.9.2"}):
                self.command("lock-align", ["cargo", "update", "-p", f"malachite-bigint@{version}", "--precise", "0.9.2"])
        packages = tomllib.loads(path.read_text(encoding="utf-8"))["package"]
        if {p["version"] for p in packages if p["name"] == "malachite-bigint"} != {"0.9.2"}:
            raise ValueError("RustPython BigInt ABI mismatch")
        shutil.copyfile(path, self.output / "Cargo.lock")
        self.report["lock_sha256"] = hashlib.sha256(path.read_bytes()).hexdigest()

    def command(self, name: str, argv: list[str]) -> None:
        args = [sys.executable if argv[0] == "python" else argv[0], *argv[1:]]
        path = self.output / f"{name}.log"
        with path.open("w", encoding="utf-8") as log:
            process = subprocess.run(args, cwd=self.root, stdout=log, stderr=subprocess.STDOUT,
                                     env=dict(os.environ, CARGO_TERM_COLOR="never"), timeout=1800)
        print(path.read_text(encoding="utf-8", errors="replace"), end="", flush=True)
        process.check_returncode()

    def write_report(self) -> None:
        (self.output / "report.json").write_text(json.dumps(self.report, indent=2), encoding="utf-8")
