"""Run planned actions with evidence, without workflow-specific logic."""

import json
import os
import platform
import subprocess
import sys
import time
from pathlib import Path

from . import lock, sources
from .config import resolve
from .console import echo


class Runner:
    """Execute a resolved build plan and retain per-action evidence."""

    def __init__(self, root: Path, config: dict, plan: dict) -> None:
        """Initialize the repository paths, plan and initial build report."""
        self.root, self.config, self.plan = root, config, plan
        self.output = root / "build"
        self.logs = self.output / "logs"
        self.logs.mkdir(parents=True, exist_ok=True)
        system = {"Linux": "linux", "Windows": "windows", "Darwin": "macos"}
        self.report = {
            "profile": plan["profile"],
            "platform": system[platform.system()],
            "toolchain": config["toolchain"],
            "plan": plan,
            "actions": [],
            "result": "failed",
        }
        budget = config.get("timing_budgets", {}).get(plan["profile"])
        if budget is not None and plan["actions"] == resolve(
            config["actions"], config["profiles"][plan["profile"]]["actions"]
        ):
            self.report["action_budget_seconds"] = budget

    def run(self) -> int:
        """Execute each selected action and return a nonzero status on failure."""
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
                        sources.prepare(
                            self.root,
                            self.config["sources"],
                            self.output / "sources.json",
                        )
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
        """Prepare and record the exact Cargo lock used by the build."""
        self.report["cargo_lock_sha256"] = lock.prepare(
            self.root, self.config["lock"], self.output, self.command
        )

    def command(self, name: str, argv: list[str]) -> None:
        """Run an action in the repository and retain its combined output."""
        args = [sys.executable if argv[0] == "python" else argv[0], *argv[1:]]
        path = self.logs / f"{name}.log"
        with path.open("w", encoding="utf-8") as log:
            process = subprocess.run(
                args,
                cwd=self.root,
                stdout=log,
                stderr=subprocess.STDOUT,
                env=dict(
                    os.environ, CARGO_TERM_COLOR="never", PYTHONIOENCODING="utf-8"
                ),
                timeout=1800,
            )
        echo(path.read_text(encoding="utf-8", errors="replace"))
        process.check_returncode()

    def write_report(self) -> None:
        """Persist the current action results and overall build status."""
        (self.output / "report.json").write_text(
            json.dumps(self.report, indent=2), encoding="utf-8"
        )
