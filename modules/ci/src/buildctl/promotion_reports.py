"""Verify existing extended qualification archives without extracting or executing them."""

import base64
import hashlib
import io
import json
import zipfile

import yaml

from .config import resolve
from .sources import git_blob

MAX_ARCHIVE = 128 * 1024 * 1024
MAX_JSON = 4 * 1024 * 1024
MAX_BINARY = 96 * 1024 * 1024
PLATFORMS = {"evidence-Linux-X64": "linux", "evidence-Windows-X64": "windows"}


def require(condition, reason):
    """Reject missing or inconsistent qualification evidence."""
    if not condition:
        raise ValueError(reason)


def expected_inputs(fetch, repo, revision):
    """Load exact committed qualification policy, source pins and lock identity."""

    def read(path):
        row = fetch(f"repos/{repo}/contents/{path}?ref={revision}")
        require(row["encoding"] == "base64", f"unsupported encoding: {path}")
        data = base64.b64decode(row["content"])
        require(git_blob(data) == row["sha"], f"incorrect Git blob: {path}")
        return data

    config = yaml.safe_load(read("ci.yml"))
    sources = json.loads(read("runtime/sources.json"))
    lock = read("Cargo.lock")
    primary = config["extended_profile"]
    spec = config["profiles"][primary]
    require(spec["platforms"] == ["linux", "windows"], "unexpected platform policy")
    secondary = spec["secondary_profile"]
    return {
        "revision": revision,
        "toolchain": config["toolchain"],
        "profiles": {
            platform: {
                "profile": name,
                "actions": resolve(
                    config["actions"], config["profiles"][name]["actions"]
                ),
            }
            for platform, name in (("linux", primary), ("windows", secondary))
        },
        "sources": {
            "forge": sources["forge"]["commit"],
            "forge_step": sources["forge"]["step"],
            "forge_package_version": sources["forge"]["package_version"],
            "stdlib": sources["stdlib"]["commit"],
        },
        "lock_sha256": hashlib.sha256(lock).hexdigest(),
    }


def verify_archive(data, artifact, expected):
    """Verify archive bytes, resolved actions, source pins and actual binary hashes."""
    require(
        len(data) == artifact["size_in_bytes"]
        and len(data) <= MAX_ARCHIVE
        and "sha256:" + hashlib.sha256(data).hexdigest() == artifact["digest"],
        "archive size or digest mismatch",
    )
    platform = PLATFORMS[artifact["name"]]
    spec = expected["profiles"][platform]
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        names = archive.namelist()
        require(len(names) == len(set(names)), "duplicate archive member")

        def read(name, limit=MAX_JSON):
            info = archive.getinfo(name)
            require(info.file_size <= limit, f"oversized archive member: {name}")
            return archive.read(info)

        def document(name):
            return json.loads(read(name))

        def digest(name, limit=MAX_JSON):
            return hashlib.sha256(read(name, limit)).hexdigest()

        report = document("report.json")
        actions = spec["actions"]
        require(
            report["result"] == "passed"
            and report["platform"] == platform
            and report["profile"] == spec["profile"]
            and report["toolchain"] == expected["toolchain"]
            and report["plan"]["profile"] == spec["profile"]
            and report["plan"]["actions"] == actions
            and [action["name"] for action in report["actions"]] == actions
            and all(action["result"] == "passed" for action in report["actions"]),
            "incomplete or different qualification report",
        )
        lock = expected["lock_sha256"]
        require(
            report["cargo_lock_sha256"] == lock and digest("Cargo.lock") == lock,
            "committed lock mismatch",
        )
        sources = document("sources.json")
        require(
            all(
                sources.get(key) == value for key, value in expected["sources"].items()
            ),
            "committed source identity mismatch",
        )
        guest = document("validation-guest.json")
        worker = document("validation-worker/manifest.json")
        identity = {
            "runtime_revision": expected["revision"],
            "forge_step": sources["forge_step"],
            "forge_revision": sources["forge"],
            "guest_sha256": digest("forge_source_input.wasm", MAX_BINARY),
        }
        executable = "forge-validation-worker" + (
            ".exe" if platform == "windows" else ""
        )
        require(
            guest["schema"] == worker["schema"] == 2
            and worker["result"] == "passed"
            and guest["guest"] == "forge_source_input.wasm"
            and guest["identity"] == worker["identity"] == identity
            and guest["lock_sha256"] == worker["lock_sha256"] == [lock]
            and worker["executable"] == executable
            and worker["executable_sha256"]
            == digest("validation-worker/" + executable, MAX_BINARY),
            "guest or worker identity mismatch",
        )
    return {
        "artifact_id": artifact["id"],
        "platform": platform,
        "profile": spec["profile"],
        "action_count": len(actions),
        "archive_digest": artifact["digest"],
        "runtime_revision": expected["revision"],
    }
