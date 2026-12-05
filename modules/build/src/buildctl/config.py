"""Read and validate the declarative build graph."""

import re
from pathlib import Path

from .configuration import read_config

PLATFORMS = {"linux", "windows", "macos"}
RUNNERS = {"windows": "windows-latest", "macos": "macos-latest"}
HANDLERS = {"lock", "sources"}


def load(path: Path) -> dict:
    """Load and validate the repository action and profile configuration."""
    config = read_config(path)
    if config["schema"] != 1:
        raise ValueError("Unsupported schema")
    actions, profiles = config["actions"], config["profiles"]
    resolve(actions, list(actions))
    for name, action in actions.items():
        if ("command" in action) == ("handler" in action):
            raise ValueError(f"{name}: require exactly one command or handler")
        if "handler" in action and action["handler"] not in HANDLERS:
            raise ValueError(f"{name}: unknown handler")
        if "command" in action and (
            not isinstance(action["command"], list)
            or not action["command"]
            or not all(isinstance(v, str) for v in action["command"])
        ):
            raise ValueError(f"{name}: invalid argv")
    if config["default_profile"] not in profiles:
        raise ValueError("Invalid default profile")
    for profile in profiles.values():
        resolve(actions, profile["actions"])
        platforms = profile["platforms"]
        if (
            not platforms
            or platforms[0] != "linux"
            or len(set(platforms)) != len(platforms)
            or not set(platforms) <= PLATFORMS
        ):
            raise ValueError("Invalid platforms; Linux must be first")
        secondary = profile.get("secondary_profile")
        if len(platforms) > 1:
            if secondary not in profiles or profiles[secondary]["platforms"] != [
                "linux"
            ]:
                raise ValueError("Invalid secondary profile")
        elif secondary is not None:
            raise ValueError("Unexpected secondary profile")
        if not re.fullmatch(r"[a-z0-9-]+", profile["cache"]):
            raise ValueError("Invalid cache lane")
    budgets = config.get("timing_budgets", {})
    if not isinstance(budgets, dict) or any(
        name not in profiles or type(value) is not int or value <= 0
        for name, value in budgets.items()
    ):
        raise ValueError("Invalid advisory timing budget")
    return config


def resolve(actions: dict, selected: list[str]) -> list[str]:
    """Resolve selected actions and their dependencies in execution order."""
    ordered, active = [], set()

    def visit(name: str) -> None:
        if name in active:
            raise ValueError(f"Dependency cycle: {name}")
        if name in ordered:
            return
        if name not in actions:
            raise ValueError(f"Unknown action: {name}")
        active.add(name)
        for dependency in actions[name]["needs"]:
            visit(dependency)
        active.remove(name)
        ordered.append(name)

    for name in selected:
        visit(name)
    return ordered


def select(config: dict, requested: str = "") -> dict:
    """Select a configured build profile and resolve its actions."""
    profile = requested or config["selected_profile"]
    if profile not in config["profiles"]:
        raise ValueError(f"Unknown profile: {profile}")
    spec = config["profiles"][profile]
    return {
        "profile": profile,
        "actions": resolve(config["actions"], spec["actions"]),
        "platforms": spec["platforms"],
        "matrix": [RUNNERS[p] for p in spec["platforms"][1:]],
        "secondary_profile": spec.get("secondary_profile", ""),
        "cache_lane": spec["cache"],
    }
