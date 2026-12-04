"""Generate and independently verify a full HD host-owned PNG artifact."""
import hashlib
import json
import random
import struct
import zlib
from .guest_build import OUT


def prepare():
    width,height=1920,1080
    data=random.Random(137).randbytes(width*height*3)
    pixels=b"".join(b"\0"+data[i:i+width*3] for i in range(0,len(data),width*3))
    def chunk(kind,payload):
        return struct.pack(">I",len(payload))+kind+payload+struct.pack(">I",zlib.crc32(kind+payload))
    png=b"\x89PNG\r\n\x1a\n"+chunk(b"IHDR",struct.pack(">IIBBBBB",width,height,8,2,0,0,0))+chunk(b"IDAT",zlib.compress(pixels,6))+chunk(b"IEND",b"")
    assert len(png)>4*1024*1024
    (OUT/"artifact-proof-source.png").write_bytes(png)
    path=OUT/"artifact-proof-input.json"
    doc={"bytes":len(png),"sha256":hashlib.sha256(png).hexdigest(),"width":width,"height":height}
    path.write_text(json.dumps(doc),encoding="utf-8")
    return path,doc


def verify(report,expected,identity):
    source=(OUT/"artifact-proof-source.png").read_bytes()
    copy=(OUT/"artifact-proof.png").read_bytes()
    if (source!=copy or len(copy)!=expected["bytes"] or hashlib.sha256(copy).hexdigest()!=expected["sha256"]
            or struct.unpack(">II",copy[16:24])!=(expected["width"],expected["height"])):
        raise ValueError("Full image integrity failed")
    if (report["scope"]!="host-owned artifact example; no native CAD"
            or report["guest_sha256"]!=identity["sha256"]
            or report["image_bytes"]!=len(copy)
            or report["image_sha256"]!=expected["sha256"]
            or report["metadata_reply_bytes"]>512
            or report["cases"]!=["allowed","wrong-run","wrong-handle","cleanup","denied","corrupt","oversize","recovery"]
            or report["raw_payload_logged"]):
        raise ValueError("Invalid host artifact evidence")
    print("Full host-owned image verified:",len(copy),"bytes, metadata reply",report["metadata_reply_bytes"],"bytes")
