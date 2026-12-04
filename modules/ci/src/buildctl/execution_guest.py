"""Build the one source-execution guest and its immutable consumer identity."""
import hashlib
import json
import subprocess

from .generated import sync_tree
from .guest_build import ROOT, OUT, TARGET, PROBE, forge_guest_environment
from .wasm_exports import restrict_exports


def prepare_guest():
    OUT.mkdir(exist_ok=True)
    manifest = OUT / "execution-guest.json"
    manifest.unlink(missing_ok=True)
    lock = (ROOT / "Cargo.lock").read_bytes()
    try:
        sync_tree(ROOT / "src/frozen", PROBE / "src/frozen")
        subprocess.run(["rustup", "target", "add", TARGET], check=True, timeout=300)
        subprocess.run(["cargo", "build", "--locked", "--manifest-path", str(PROBE / "Cargo.toml"),
                        "--profile", "guest", "--target", TARGET, "--no-default-features",
                        "--features", "source-input,staged-callback"],
                       env=forge_guest_environment(ROOT / "target"), check=True, timeout=1500)
        raw = (ROOT / "target" / TARGET / "guest/forge_wasm_fixtures.wasm").read_bytes()
        guest, exports = restrict_exports(raw, source_input=True)
        module = OUT / "forge_staged_source.wasm"
        module.write_bytes(guest)
        revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
        forge = json.loads((ROOT / "runtime/sources.json").read_text(encoding="utf-8"))["forge"]
        manifest.write_text(json.dumps({
            "schema": 1, "guest": module.name, "identity": {
                "runtime_revision": revision, "forge_revision": forge["commit"],
                "sha256": hashlib.sha256(guest).hexdigest(), "abi": 1,
            }, "lock_sha256": hashlib.sha256(lock).hexdigest(),
        }, indent=2), encoding="utf-8")
        return module, guest, exports
    finally:
        if (ROOT / "Cargo.lock").read_bytes() != lock:
            raise RuntimeError("Execution guest changed committed lock")


if __name__ == "__main__":
    prepare_guest()
