"""Read and validate the declarative build graph."""
from pathlib import Path
import re
import yaml

RUNNERS = {"ubuntu-latest", "windows-latest", "macos-latest"}
HANDLERS = {"lock", "sources"}


def load(path: Path) -> dict:
    config = yaml.safe_load(path.read_text(encoding="utf-8"))
    if config["schema"] != 1:
        raise ValueError("Unsupported schema")
    actions, profiles = config["actions"], config["profiles"]
    resolve(actions, list(actions))
    for name, action in actions.items():
        if ("command" in action) == ("handler" in action):
            raise ValueError(f"{name}: require exactly one command or handler")
        if "handler" in action and action["handler"] not in HANDLERS:
            raise ValueError(f"{name}: unknown handler")
        if "command" in action and (not isinstance(action["command"], list)
                                     or not action["command"]
                                     or not all(isinstance(v, str) for v in action["command"])):
            raise ValueError(f"{name}: invalid argv")
    if config["default_profile"] not in profiles:
        raise ValueError("Invalid default profile")
    for profile in profiles.values():
        resolve(actions, profile["actions"])
        runners = profile["runners"]
        if not runners or runners[0] != "ubuntu-latest" or len(set(runners)) != len(runners) or not set(runners) <= RUNNERS:
            raise ValueError("Invalid runners; Linux must be first")
        if not re.fullmatch(r"[a-z0-9-]+", profile["cache"]):
            raise ValueError("Invalid cache lane")
    return config


def resolve(actions: dict, selected: list[str]) -> list[str]:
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


def select(config: dict, requested: str = "", title: str = "") -> dict:
    prefix = re.match(r"^\[([a-z-]+)\]", title)
    profile = requested or (prefix[1] if prefix and prefix[1] in config["profiles"] else config["default_profile"])
    if profile not in config["profiles"]:
        raise ValueError(f"Unknown profile: {profile}")
    spec = config["profiles"][profile]
    return {"profile": profile, "actions": resolve(config["actions"], spec["actions"]),
            "secondary": spec["runners"][1:], "cache": spec["cache"]}
