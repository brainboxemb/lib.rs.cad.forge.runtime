"""Same CLI convention as Forge CAD Remote; plan before executing."""
import argparse
import hashlib
import json
import os
from pathlib import Path

from .config import load, resolve, select
from .runner import Runner

ROOT = Path(__file__).resolve().parents[1]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--profile", default=os.environ.get("BUILD_PROFILE", ""))
    parser.add_argument("--pr-title", default=os.environ.get("PR_TITLE", ""))
    parser.add_argument("--action", action="append")
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--github-output", type=Path)
    args = parser.parse_args()
    config = load(ROOT / "build.yml")
    plan = select(config, args.profile, args.pr_title)
    if args.action:
        if args.github_output:
            parser.error("CI must use a configured profile, not an action override")
        plan["actions"] = resolve(config["actions"], args.action)
    fingerprint = hashlib.sha256()
    for name in config.get("cache_inputs", []):
        fingerprint.update(name.encode("utf-8") + b"\0" + (ROOT / name).read_bytes())
    plan["input_key"] = fingerprint.hexdigest()
    if plan["matrix"] and not (ROOT / config["lock"]["path"]).is_file():
        raise ValueError("Cross-platform qualification requires a committed lock")
    print(json.dumps(plan, indent=2), flush=True)
    if args.github_output:
        with args.github_output.open("a", encoding="utf-8") as stream:
            outputs = {**plan, "matrix": json.dumps(plan["matrix"]),
                       "rust": config["toolchain"]["rust"]}
            for key in ("profile", "matrix", "secondary_profile", "cache_lane", "input_key", "rust"):
                stream.write(f"{key}={outputs[key]}\n")
    return 0 if args.dry_run else Runner(ROOT, config, plan).run()


if __name__ == "__main__":
    raise SystemExit(main())
