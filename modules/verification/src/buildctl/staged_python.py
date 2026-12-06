"""Separate fixed-source Python callback experiment; no arbitrary source or CAD."""

import hashlib
import json
import os
import subprocess

from .generated import sync_tree
from .guest_build import OUT, ROOT, TARGET, forge_guest_environment
from .staged_abi import CASES as WAT_CASES
from .staged_abi import verify as verify_wat
from .wasm_exports import restrict_exports

GUEST = ROOT / "crates/forge-runtime-guest"
HOST = ROOT / "crates/forge-runtime-host"
GUEST_TARGET = ROOT / "target"
HOST_TARGET = ROOT / "target"
BOX = "from cbpf import Box\nmodel = Box(60,40,10,name='FixtureBody')\n"
RAW_BOX = json.dumps(
    dict(
        length=60,
        width=40,
        height=10,
        corner=[-30, -20, -5],
        body_name="FixtureBody",
        operation="new",
    )
)
CASES = {
    "forge-box": (2, 2, 2, None, True, None),
    "forge-host-failure": (1, 1, 0, "Host", False, None),
    "caught-unknown": (1, 0, 0, "Policy", True, 1),
    "caught-duplicate": (1, 0, 0, "Policy", True, 1),
    "caught-excess": (3, 2, 2, "Quota", True, 1),
    "caught-denial-retry": (2, 0, 0, "Policy", True, 2),
    "forged-success": (0, 0, 0, "Sequence", True, None),
    "syntax-error": (0, 0, 0, "Guest", False, None),
    "fresh-recovery": (2, 2, 2, None, True, None),
}


def fixtures() -> list[dict]:
    """Construct the fixed Python staged execution fixtures."""

    def stage(source):
        return {"source": source, "stage": True, "ast": False, "resource": False}

    def script(source):
        return {
            "source": "import encodings\nimport json\nfrom _forge_host import call\n"
            + source,
            "stage": False,
            "ast": True,
            "resource": False,
        }

    def caught(requests):
        return script(
            "caught=0\nfor name,args in " + repr(requests) + ":\n"
            "    try: call(name,args)\n"
            "    except RuntimeError: caught+=1\n"
            "result={'ok':True,'caught':caught}\n"
        )

    return [
        stage(BOX),
        stage(BOX),
        caught([("document.open", "{}")]),
        caught([("solid.box", '{"length":60,"length":60}')]),
        script(
            "from _forge_runtime.runner import run\nresult=json.loads(run("
            + repr(BOX)
            + ", '<bundled>', True))\nassert result['ok']\n"
            "try: call('inspect.measure','{}')\nexcept RuntimeError: result['caught']=1\n"
        ),
        caught([("document.open", "{}"), ("solid.box", RAW_BOX)]),
        script("result={'ok':True}\n"),
        stage("from cbpf import Box\nmodel = Box(\n"),
        stage(BOX),
    ]


def verify(report: dict) -> bool:
    """Check staged Python execution, denial and resource outcomes."""
    if report.get("result") != "passed" or report.get("imports") != [
        "forge_stage.call"
    ]:
        return False
    if report.get("exports") != [
        "forge_fixed_fixture",
        "forge_fixed_result_len",
        "forge_fixed_result_ptr",
        "memory",
    ]:
        return False
    rows = report.get("cases")
    if not isinstance(rows, list) or [r.get("name") for r in rows] != list(CASES):
        return False
    for row, (attempts, calls, delivered, failure, ok, caught) in zip(
        rows, CASES.values(), strict=True
    ):
        if (
            row.get("attempts"),
            row.get("peer_calls"),
            row.get("policy_calls"),
            row.get("delivered"),
            row.get("failure"),
        ) != (attempts, calls, calls, delivered, failure):
            return False
        if row.get("authorized") is not (failure is None):
            return False
        result = row.get("python", {})
        if result.get("ok") is not ok or result.get("caught") != caught:
            return False
        if row["name"] in ("forge-box", "fresh-recovery", "caught-excess"):
            if (
                result.get("bodies") != ["FixtureBody"]
                or result.get("volumes_mm3") != [24000]
                or result.get("native_calls") != 1
            ):
                return False
        if row["name"] == "forge-host-failure":
            d = result.get("diagnostic", {})
            if (
                d.get("code") != "BACKEND_COMMAND_FAILED"
                or d.get("details", {}).get("operation") != "solid.box"
            ):
                return False
        if (
            row["name"] == "syntax-error"
            and result.get("diagnostic", {}).get("code") != "MODEL_SYNTAX_ERROR"
        ):
            return False
    return True


def main() -> None:
    """Build and qualify the staged Python guest and host pair."""
    OUT.mkdir(exist_ok=True)
    locks = [ROOT / "Cargo.lock"]
    before = [p.read_bytes() for p in locks]
    report = OUT / "staged-python-results.json"
    wat = OUT / "staged-python-wat-regression.json"
    for p in (report, wat, OUT / "staged-python-verification.json"):
        p.unlink(missing_ok=True)
    try:
        frozen = GUEST / "src/frozen"
        sync_tree(ROOT / "src/frozen", frozen)
        source = GUEST / "tests/qualification/fixtures/sources.json"
        source.parent.mkdir(exist_ok=True)
        source.write_text(json.dumps(fixtures()), encoding="utf-8")
        subprocess.run(["rustup", "target", "add", TARGET], check=True, timeout=300)
        env = forge_guest_environment(GUEST_TARGET)
        subprocess.run(
            [
                "cargo",
                "build",
                "--locked",
                "--manifest-path",
                str(GUEST / "Cargo.toml"),
                "--profile",
                "guest",
                "--target",
                TARGET,
                "--no-default-features",
                "--features",
                "fixed-fixtures,staged-callback",
            ],
            env=env,
            check=True,
            timeout=1500,
        )
        raw = (GUEST_TARGET / TARGET / "guest/forge_wasm_fixtures.wasm").read_bytes()
        restricted, inventory = restrict_exports(raw)
        module = OUT / "forge_staged_python.wasm"
        module.write_bytes(restricted)
        subprocess.run(
            [
                "cargo",
                "build",
                "--locked",
                "--manifest-path",
                str(HOST / "Cargo.toml"),
                "--profile",
                "host",
                "--features",
                "staged-abi",
                "--bin",
                "staged-abi",
            ],
            env=dict(os.environ, CARGO_TARGET_DIR=str(HOST_TARGET)),
            check=True,
            timeout=1500,
        )
        subprocess.run(
            [
                "cargo",
                "test",
                "--locked",
                "--manifest-path",
                str(HOST / "Cargo.toml"),
                "--profile",
                "host",
                "--features",
                "staged-abi",
                "--lib",
                "named_callback::tests",
            ],
            env=dict(os.environ, CARGO_TARGET_DIR=str(HOST_TARGET)),
            check=True,
            timeout=300,
        )
        suffix = ".exe" if os.name == "nt" else ""
        binary = HOST_TARGET / "host" / f"staged-abi{suffix}"
        subprocess.run([str(binary), str(wat)], check=True, timeout=60)
        if not verify_wat(json.loads(wat.read_text())):
            raise RuntimeError("Fixed WAT regression failed")
        subprocess.run([str(binary), str(report), str(module)], check=True, timeout=600)
        if not verify(json.loads(report.read_text())):
            raise RuntimeError("Fixed Python staging evidence mismatch")
        (OUT / "staged-python-verification.json").write_text(
            json.dumps(
                {
                    "result": "passed",
                    "python_cases": len(CASES),
                    "wat_cases": len(WAT_CASES),
                    "guest_opt_level": 1,
                    "guest_sha256": hashlib.sha256(restricted).hexdigest(),
                    "raw_guest_sha256": hashlib.sha256(raw).hexdigest(),
                    "raw_exports": inventory,
                    "fixture_sha256": hashlib.sha256(source.read_bytes()).hexdigest(),
                    "host_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
                    "lock_sha256": [
                        hashlib.sha256(data).hexdigest() for data in before
                    ],
                },
                indent=2,
            )
        )
    finally:
        if [p.read_bytes() for p in locks] != before:
            raise RuntimeError("Qualification changed a committed lock")


if __name__ == "__main__":
    main()
