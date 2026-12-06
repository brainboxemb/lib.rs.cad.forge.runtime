"""Select narrow verified change profiles without weakening promotion gates."""

import json
import re
import subprocess
from pathlib import Path

from .refresh_forge import update_metadata

# Deliberately exclude packaged manuals, CHANGELOG, licenses, release policy,
# preview instructions, generated references, build and machine-readable inputs.
NARRATIVE = frozenset(
    {
        "README.md",
        "AGENTS.md",
        "docs/design.md",
        "docs/plan.md",
        "docs/handoff.md",
        "docs/log.md",
        "docs/changes/README.md",
        "docs/ci_performance.md",
        "docs/rust_standard.md",
    }
)
CHANGE = re.compile(r"docs/changes/[0-9]{4}-[a-z0-9][a-z0-9-]*\.md\Z")
SHA = re.compile(r"[0-9a-f]{40}\Z")
SOURCE = "runtime/sources.json"
REPLAY = "runtime/execution-replay.json"
LICENSE = "LICENSES/source-status.json"
CBPF_METADATA = {SOURCE, REPLAY, LICENSE}


def is_narrative_only(root: Path, base: str) -> bool:
    """Require the exact event base as first parent of the checked-out tree.

    Shallow/missing/stale/forced/multi-commit history, empty diff, deletion,
    rename and unusual modes fall back to the normal build. No pathspec filter
    is applied to Git: every changed entry must be independently admitted.
    """
    raw = _checked_diff(root, base)
    return raw is not None and _narrative_diff(raw)


def select_profile(
    config: dict,
    normal: str,
    requested: str,
    target: str,
    actions: list[str] | None,
    root: Path,
    base: str,
) -> str:
    """Choose narrative or CBPF acceptance only from an exact reviewed diff."""
    if (
        requested
        or target
        or actions
        or normal
        not in {
            config["default_profile"],
            config["extended_profile"],
        }
    ):
        return normal
    raw = _checked_diff(root, base)
    if raw is None:
        return normal
    if _narrative_diff(raw):
        return "plan"
    if (
        normal == config["default_profile"]
        and "cbpf-update" in config.get("profiles", {})
        and _metadata_changed(raw)
    ):
        if _cbpf_update_diff(root, base, raw):
            return "cbpf-update"
        return config["extended_profile"]
    return normal


def _checked_diff(root: Path, base: str) -> bytes | None:
    if not SHA.fullmatch(base) or base == "0" * 40:
        return None
    try:
        first_parent = subprocess.check_output(
            ["git", "rev-parse", "HEAD^1"],
            cwd=root,
            stderr=subprocess.DEVNULL,
            text=True,
            timeout=10,
        ).strip()
        if first_parent != base:
            return None
        return subprocess.check_output(
            ["git", "diff", "--raw", "-z", "--no-renames", base, "HEAD", "--"],
            cwd=root,
            stderr=subprocess.DEVNULL,
            timeout=10,
        )
    except (OSError, ValueError, UnicodeError, subprocess.SubprocessError):
        return None


def _metadata_changed(raw: bytes) -> bool:
    paths = raw.split(b"\0")[1::2]
    return any(path.encode() in paths for path in CBPF_METADATA)


def _cbpf_update_diff(root: Path, base: str, raw: bytes) -> bool:
    entries = raw[:-1].split(b"\0")
    if not raw.endswith(b"\0") or len(entries) % 2:
        return False
    changed = set()
    try:
        for header, path in zip(entries[::2], entries[1::2]):
            name = path.decode("utf-8")
            if name in CBPF_METADATA:
                fields = header.split()
                if (
                    len(fields) != 5
                    or fields[0] != b":100644"
                    or fields[1] != b"100644"
                    or fields[4] != b"M"
                ):
                    return False
                changed.add(name)
            elif not _narrative_diff(header + b"\0" + path + b"\0"):
                return False
        if SOURCE not in changed:
            return False
        before = [_read_json(root, base, path) for path in (SOURCE, REPLAY, LICENSE)]
        after = [_read_json(root, "HEAD", path) for path in (SOURCE, REPLAY, LICENSE)]
        files = [row for case in after[1]["cases"] for row in case["files"]]
        rows = {row["path"]: row for row in files}
        candidate = after[0]["forge"]
        if candidate["commit"] == before[0]["forge"]["commit"]:
            return False
        expected = update_metadata(before[0], candidate, before[1], before[2], rows)
        return tuple(after) == expected
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError):
        return False


def _read_json(root: Path, revision: str, path: str) -> dict:
    raw = subprocess.check_output(
        ["git", "show", f"{revision}:{path}"],
        cwd=root,
        stderr=subprocess.DEVNULL,
        timeout=10,
    )
    return json.loads(raw)


def _narrative_diff(raw: bytes) -> bool:
    if not raw or not raw.endswith(b"\0"):
        return False
    entries = raw[:-1].split(b"\0")
    if len(entries) % 2:
        return False
    for header, path in zip(entries[::2], entries[1::2]):
        # A regular non-executable Markdown addition or modification only.
        fields = header.split()
        if len(fields) != 5 or fields[1] != b"100644":
            return False
        if (fields[0], fields[4]) not in {
            (b":100644", b"M"),
            (b":000000", b"A"),
        }:
            return False
        try:
            name = path.decode("utf-8", errors="strict")
        except UnicodeError:
            return False
        if name not in NARRATIVE and not CHANGE.fullmatch(name):
            return False
    return True
