"""CLI shared by developer machines and generic CI."""
import argparse
import hashlib
import json
import os
from pathlib import Path

from .config import load, select
from .runner import Runner

ROOT = Path(__file__).resolve().parents[1]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=["plan", "run"])
    parser.add_argument("--profile", default=os.environ.get("BUILD_PROFILE", ""))
    parser.add_argument("--title", default=os.environ.get("PR_TITLE", ""))
    parser.add_argument("--github-output", type=Path)
    args = parser.parse_args()
    config = load(ROOT / "build.yml")
    plan = select(config, args.profile, args.title)
    fingerprint = hashlib.sha256()
    for name in config.get("cache_inputs", []):
        fingerprint.update(name.encode("utf-8") + b"\0" + (ROOT / name).read_bytes())
    plan["input_key"] = fingerprint.hexdigest()
    if plan["secondary"] and not (ROOT / config["lock"]["path"]).is_file():
        raise ValueError("Cross-platform qualification requires a committed lock")
    print(json.dumps(plan, indent=2), flush=True)
    if args.github_output:
        with args.github_output.open("a", encoding="utf-8") as stream:
            for key, value in {"profile": plan["profile"], "secondary": json.dumps(plan["secondary"]),
                               "cache": plan["cache"], "input_key": plan["input_key"]}.items():
                stream.write(f"{key}={value}\n")
    return Runner(ROOT, config, plan).run() if args.command == "run" else 0


if __name__ == "__main__":
    raise SystemExit(main())
