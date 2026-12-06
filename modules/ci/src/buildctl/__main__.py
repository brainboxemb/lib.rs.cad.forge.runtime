"""Select a build and invoke the modular Runtime controller."""

import argparse
import json
import os
from pathlib import Path

from .change_scope import select_profile
from .ci_support import (
    ci_profile,
    dispatch_profile,
    promotion_run,
    provision_runner,
    runner_plan,
    write_outputs,
)
from .config import load, resolve, select
from .runner import Runner

ROOT = Path(__file__).resolve().parents[4]


def main() -> int:
    """Select, display or execute the requested repository build plan."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--profile", default=os.environ.get("BUILD_PROFILE", ""))
    parser.add_argument(
        "--extended",
        action="store_true",
        default=os.environ.get("BUILD_EXTENDED") == "1",
    )
    parser.add_argument("--target", default=os.environ.get("BUILD_TARGET", ""))
    parser.add_argument("--action", action="append")
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--prepare-runner", action="store_true")
    parser.add_argument("--github-output", type=Path)
    args = parser.parse_args()
    if args.action and (args.github_output or args.prepare_runner):
        parser.error("CI uses a configured profile, not an action override")
    config = load(ROOT / "build.yml")
    normal = ci_profile(config, args.profile, args.extended)
    if (
        args.dry_run
        and args.github_output
        and os.environ.get("GITHUB_BASE_REF") != "main"
    ):
        normal = select_profile(
            config,
            normal,
            args.profile,
            args.target,
            args.action,
            ROOT,
            os.environ.get("BUILD_DIFF_BASE", ""),
        )
    base = select(config, dispatch_profile(config, normal, args.target))
    if args.target:
        base["matrix"] = []
    if args.action:
        base["actions"] = resolve(config["actions"], args.action)
        base["matrix"] = []
    plan = runner_plan(ROOT, config, base)
    if plan["matrix"] and not (ROOT / config["lock"]["path"]).is_file():
        raise ValueError("Cross-platform qualification requires a committed lock")
    if (
        args.dry_run
        and args.github_output
        and args.extended
        and plan["profile"] == config["extended_profile"]
    ):
        plan["promotion_run"] = promotion_run(ROOT, plan)
    print(json.dumps(plan, indent=2), flush=True)
    if args.github_output:
        write_outputs(args.github_output, plan)
    if args.dry_run:
        return 0
    if args.prepare_runner:
        provision_runner(ROOT, config, plan)
        return 0
    return Runner(ROOT, config, plan).run()


if __name__ == "__main__":
    raise SystemExit(main())
