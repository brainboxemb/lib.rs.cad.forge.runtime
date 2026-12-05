"""Branch-only full-image / generic large JSON transport qualification."""

import base64
import hashlib
import json
import os
import random
import struct
import subprocess
import zlib
from pathlib import Path

from .guest_build import OUT, ROOT
from .sources import materialize


def prepare() -> tuple[Path, dict, list[dict]]:
    """Build deterministic and recorded image payload fixtures for transport qualification."""
    lock = (ROOT / "Cargo.lock").read_bytes()
    try:
        manifest = OUT / "execution-guest-v2.json"
        doc = json.loads(manifest.read_text(encoding="utf-8"))
        identity = doc["identity"]
        module = OUT / doc["guest"]
        if (
            doc["schema"] != 1
            or identity["abi"] != 2
            or identity["runtime_revision"]
            != subprocess.check_output(
                ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True
            ).strip()
            or identity["forge_revision"]
            != json.loads((ROOT / "runtime/sources.json").read_text(encoding="utf-8"))[
                "forge"
            ]["commit"]
            or doc["lock_sha256"] != hashlib.sha256(lock).hexdigest()
            or identity["sha256"] != hashlib.sha256(module.read_bytes()).hexdigest()
        ):
            raise ValueError("Invalid trusted ABI 2 execution guest identity")
        subprocess.run(
            [
                "cargo",
                "test",
                "--locked",
                "--manifest-path",
                str(ROOT / "crates/forge-runtime-host/Cargo.toml"),
                "--profile",
                "host",
                "--features",
                "execution",
                "--test",
                "transport_config",
                "--",
                "--nocapture",
            ],
            env=dict(
                os.environ,
                CARGO_TARGET_DIR=str(ROOT / "target"),
                FORGE_TRANSPORT_GUEST=str(module),
            ),
            check=True,
            timeout=600,
        )
        fixtures = []
        for name, size, encoding in [
            ("png-base64-512", 512, "base64"),
            ("png-array-160", 160, "array"),
            ("png-array-512", 512, "array"),
        ]:
            data = _png(size, size)
            path = OUT / (name + ".png")
            path.write_bytes(data)
            digest = hashlib.sha256(data).hexdigest()
            payload = {
                "mime": "image/png",
                "sha256": digest,
                "bytes": list(data)
                if encoding == "array"
                else base64.b64encode(data).decode("ascii"),
            }
            fixtures.append(
                {
                    "name": name,
                    "encoding": encoding,
                    "width": size,
                    "height": size,
                    "bytes": len(data),
                    "sha256": digest,
                    "reply_bytes": len(
                        json.dumps(
                            payload, separators=(",", ":"), sort_keys=True
                        ).encode()
                    ),
                    "payload": payload,
                }
            )
        catalog = {
            "repo": "brainboxemb/2026-011-02.cad.solidcraft",
            "commit": "549721b3c76899db1c00d655cc6afc6b45490084",
        }
        cache = ROOT / ".cache/python-sources"
        cache.mkdir(parents=True, exist_ok=True)
        for label, row in [
            (
                "catalog-mft",
                {
                    "path": "dev/models/simple-mft-assembly/model.png",
                    "bytes": 225138,
                    "blob": "6155fdc1b286f13cac645f3ffeabd9cb9c1b28ab",
                },
            ),
            (
                "catalog-center",
                {
                    "path": "dev/models/hub75-frame-coupler-center/model.png",
                    "bytes": 57886,
                    "blob": "7d08ca3846dc10c33b1ac29fcd5dd47376d24dc9",
                },
            ),
        ]:
            path = OUT / (label + ".png")
            materialize(catalog, row, path, cache)
            data = path.read_bytes()
            if data[:8] != b"\x89PNG\r\n\x1a\n" or data[12:16] != b"IHDR":
                raise ValueError("Invalid actual catalog PNG")
            width, height = struct.unpack(">II", data[16:24])
            digest = hashlib.sha256(data).hexdigest()
            for encoding in ("base64", "array"):
                payload = {
                    "mime": "image/png",
                    "sha256": digest,
                    "bytes": list(data)
                    if encoding == "array"
                    else base64.b64encode(data).decode("ascii"),
                }
                fixtures.append(
                    {
                        "name": label + "-" + encoding,
                        "encoding": encoding,
                        "width": width,
                        "height": height,
                        "bytes": len(data),
                        "sha256": digest,
                        "reply_bytes": len(
                            json.dumps(
                                payload, separators=(",", ":"), sort_keys=True
                            ).encode()
                        ),
                        "payload": payload,
                        "catalog": catalog,
                        "blob": row,
                    }
                )
        (OUT / "large-payload-fixtures.json").write_text(
            json.dumps({"cases": fixtures}, separators=(",", ":")), encoding="utf-8"
        )
        return manifest, identity, fixtures
    finally:
        if (ROOT / "Cargo.lock").read_bytes() != lock:
            raise RuntimeError("Large payload candidate changed committed lock")


def verify(report: dict, identity: dict, fixtures: list[dict]) -> None:
    """Verify payload boundaries, delivery integrity, recovery and default log redaction."""
    if (
        report["scope"] != "synthetic complete PNG transport; no native CAD"
        or report["guest_sha256"] != identity["sha256"]
        or report["runtime_revision"] != identity["runtime_revision"]
        or report["forge_revision"] != identity["forge_revision"]
    ):
        raise ValueError("Invalid candidate identity")
    rows = report["cases"]
    expected = [
        ("request-edge", "guest_failed", 1, 1),
        ("request-over", "limit_exceeded", 0, 0),
        ("reply-edge", "guest_failed", 1, 1),
        ("reply-over", "limit_exceeded", 1, 0),
        ("aggregate", "limit_exceeded", 0, 0),
    ]
    if [
        (r["name"], r["status"], r["dispatched"], r["delivered"]) for r in rows[:5]
    ] != expected:
        raise ValueError("Large boundary mismatch")
    if (
        len(rows) != 5 + len(fixtures)
        or not report["recovery"]
        or report["buffer_reuse"]["delivered"] != 128
        or not report["buffer_reuse"]["integrity_verified"]
    ):
        raise ValueError("Missing complete image / recovery results")
    for row, fixture in zip(rows[5:], fixtures, strict=True):
        if (
            row["name"] != fixture["name"]
            or row["image_bytes"] != fixture["bytes"]
            or row["image_sha256"] != fixture["sha256"]
        ):
            raise ValueError("Fixture identity mismatch")
        if row["name"] != "png-array-512" and not row["integrity_verified"]:
            raise ValueError("Required complete image was not verified in guest")
        if row["integrity_verified"]:
            if (
                row["status"],
                row["dispatched"],
                row["delivered"],
                row["response_bytes"],
            ) != ("guest_failed", 1, 1, fixture["reply_bytes"]):
                raise ValueError("Image transfer was incomplete")
        elif row["status"] not in ("limit_exceeded", "timeout"):
            raise ValueError("Unexpected exploratory image failure")
    for row in rows:
        if row["raw_payload_logged"]:
            raise ValueError("Default logs exposed payload")


def _png(width: int, height: int) -> bytes:
    # Deterministic complete RGB PNG, intentionally not an easily compressed blank.
    random_bytes = random.Random(137 + width).randbytes(width * height * 3)
    pixels = b"".join(
        b"\0" + random_bytes[i : i + width * 3]
        for i in range(0, len(random_bytes), width * 3)
    )

    def chunk(kind, data):
        return (
            struct.pack(">I", len(data))
            + kind
            + data
            + struct.pack(">I", zlib.crc32(kind + data))
        )

    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(pixels, 6))
        + chunk(b"IEND", b"")
    )
