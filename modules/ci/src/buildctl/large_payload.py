"""Branch-only full-image / generic large JSON transport qualification."""
import base64
import hashlib
import json
import random
import struct
import subprocess
import zlib

from .generated import sync_tree
from .guest_build import ROOT, OUT, TARGET, PROBE, forge_guest_environment
from .wasm_exports import restrict_exports, TRANSPORT_ABI
from .sources import materialize


def _png(width, height):
    # Deterministic complete RGB PNG, intentionally not an easily compressed blank.
    random_bytes = random.Random(137 + width).randbytes(width * height * 3)
    pixels = b"".join(b"\0" + random_bytes[i:i+width*3] for i in range(0, len(random_bytes), width*3))
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(pixels, 6)) + chunk(b"IEND", b""))


def prepare():
    lock = (ROOT / "Cargo.lock").read_bytes()
    try:
        sync_tree(ROOT / "src/frozen", PROBE / "src/frozen")
        subprocess.run(["cargo", "build", "--locked", "--manifest-path", str(PROBE / "Cargo.toml"),
                        "--profile", "guest", "--target", TARGET, "--no-default-features",
                        "--features", "large-payload"],
                       env=forge_guest_environment(ROOT / "target"), check=True, timeout=1500)
        raw = (ROOT / "target" / TARGET / "guest/forge_wasm_fixtures.wasm").read_bytes()
        guest, _ = restrict_exports(raw, source_input=True, transport=True)
        module = OUT / "forge_large_payload.wasm"
        module.write_bytes(guest)
        manifest = OUT / "large-payload-guest.json"
        identity = {"abi": 3, "runtime_revision": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
                    "forge_revision": json.loads((ROOT / "runtime/sources.json").read_text(encoding="utf-8"))["forge"]["commit"],
                    "sha256": hashlib.sha256(guest).hexdigest()}
        manifest.write_text(json.dumps({"schema":1,"guest":module.name,"identity":identity,
            "lock_sha256":hashlib.sha256(lock).hexdigest(),"exports":sorted(TRANSPORT_ABI)}, indent=2),encoding="utf-8")
        fixtures = []
        for name, size, encoding in [("png-base64-512",512,"base64"),("png-array-160",160,"array"),("png-array-512",512,"array")]:
            data = _png(size,size)
            path = OUT / (name + ".png")
            path.write_bytes(data)
            digest = hashlib.sha256(data).hexdigest()
            payload = {"mime":"image/png","sha256":digest,"bytes":list(data) if encoding == "array" else base64.b64encode(data).decode("ascii")}
            fixtures.append({"name":name,"encoding":encoding,"width":size,"height":size,"bytes":len(data),
                             "sha256":digest,"reply_bytes":len(json.dumps(payload,separators=(",",":"),sort_keys=True).encode()),
                             "payload":payload})
        catalog = {"repo":"brainboxemb/2026-011-02.cad.solidcraft","commit":"549721b3c76899db1c00d655cc6afc6b45490084"}
        cache = ROOT / ".cache/python-sources"
        cache.mkdir(parents=True,exist_ok=True)
        for label,row in [
            ("catalog-mft",{"path":"dev/models/simple-mft-assembly/model.png","bytes":225138,"blob":"6155fdc1b286f13cac645f3ffeabd9cb9c1b28ab"}),
            ("catalog-center",{"path":"dev/models/hub75-frame-coupler-center/model.png","bytes":57886,"blob":"7d08ca3846dc10c33b1ac29fcd5dd47376d24dc9"}),
        ]:
            path=OUT / (label + ".png")
            materialize(catalog,row,path,cache)
            data=path.read_bytes()
            if data[:8]!=b"\x89PNG\r\n\x1a\n" or data[12:16]!=b"IHDR":
                raise ValueError("Invalid actual catalog PNG")
            width,height=struct.unpack(">II",data[16:24])
            digest=hashlib.sha256(data).hexdigest()
            for encoding in ("base64","array"):
                payload={"mime":"image/png","sha256":digest,"bytes":list(data) if encoding=="array" else base64.b64encode(data).decode("ascii")}
                fixtures.append({"name":label+"-"+encoding,"encoding":encoding,"width":width,"height":height,
                    "bytes":len(data),"sha256":digest,"reply_bytes":len(json.dumps(payload,separators=(",",":"),sort_keys=True).encode()),
                    "payload":payload,"catalog":catalog,"blob":row})
        (OUT / "large-payload-fixtures.json").write_text(json.dumps({"cases":fixtures},separators=(",",":")),encoding="utf-8")
        return manifest, identity, fixtures
    finally:
        if (ROOT / "Cargo.lock").read_bytes() != lock:
            raise RuntimeError("Large payload candidate changed committed lock")


def verify(report, identity, fixtures):
    if (report["scope"] != "synthetic complete PNG transport; no native CAD"
            or report["guest_sha256"] != identity["sha256"]
            or report["runtime_revision"] != identity["runtime_revision"]
            or report["forge_revision"] != identity["forge_revision"]):
        raise ValueError("Invalid candidate identity")
    rows = report["cases"]
    expected = [("request-edge", "guest_failed",1,1),("request-over","limit_exceeded",0,0),
                ("reply-edge","guest_failed",1,1),("reply-over","limit_exceeded",1,0),
                ("aggregate","limit_exceeded",0,0)]
    if [(r["name"],r["status"],r["dispatched"],r["delivered"]) for r in rows[:5]] != expected:
        raise ValueError("Large boundary mismatch")
    if len(rows) != 5+len(fixtures) or not report["recovery"] or report["buffer_reuse"]["delivered"]!=128 or not report["buffer_reuse"]["integrity_verified"]:
        raise ValueError("Missing complete image / recovery results")
    for row, fixture in zip(rows[5:],fixtures,strict=True):
        if row["name"] != fixture["name"] or row["image_bytes"] != fixture["bytes"] or row["image_sha256"] != fixture["sha256"]:
            raise ValueError("Fixture identity mismatch")
        if row["name"] != "png-array-512" and not row["integrity_verified"]:
            raise ValueError("Required complete image was not verified in guest")
        if row["integrity_verified"]:
            if (row["status"],row["dispatched"],row["delivered"],row["response_bytes"]) != ("guest_failed",1,1,fixture["reply_bytes"]):
                raise ValueError("Image transfer was incomplete")
        elif row["status"] not in ("limit_exceeded","timeout"):
            raise ValueError("Unexpected exploratory image failure")
    for row in rows:
        if row["raw_payload_logged"]:
            raise ValueError("Default logs exposed payload")
