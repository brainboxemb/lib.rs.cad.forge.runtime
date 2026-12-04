"""Actual immutable catalog multi-file sources, with independent CPython IR."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from .guest_build import ROOT, OUT
from .sources import materialize, safe_path

CATALOG = {"repo": "brainboxemb/2026-011-02.cad.solidcraft", "commit": "f49833c13789f9ab5620d1fa98a8a96113ddf54d"}
FORGE_REVISION = "c3458f1360f5f3eaba64eef70535c8489f975e6c"
BASE = "models/components/hub75_frame_coupler_center/forge/"
MODULE = "models.components.hub75_frame_coupler_center.forge.center_coupler"
ROWS = [
    {"path": BASE + "center_coupler.py", "blob":"7c3de5ea3e97b72281ad8e06b77fc41bfec421b3", "bytes":21335},
    {"path": BASE + "model.py", "blob":"d4adc3670ede93b94a39a7ae3df7d6d3936df71b", "bytes":342},
    {"path": BASE + "variants/plain.py", "blob":"8a8f9552b2d30fe4ce9466cc9910720e478a46eb", "bytes":346},
]

SCRIPT = """
import json, sys
from pathlib import Path
sys.path.insert(0,sys.argv[1])
sys.path.insert(0,sys.argv[2])
from forge.forge import Forge
path = Path(sys.argv[2]) / sys.argv[3]
forge = Forge()
a = forge.load_file_model(path).to_dict()
forge.close()
forge = Forge()
b = forge.load_model(path.read_bytes(), filename="document://project/"+sys.argv[3]).to_dict()
forge.close()
assert a == b, "CPython file/memory parity failed"
print(json.dumps(b,ensure_ascii=False,separators=(",",":")))
"""


def prepare():
    inventory = json.loads((ROOT / "runtime/sources.json").read_text(encoding="utf-8"))
    if inventory["forge"]["commit"] != FORGE_REVISION:
        raise ValueError("Catalog test requires exact S85 frozen source identity")
    cache = ROOT / ".cache/python-sources"
    cache.mkdir(parents=True,exist_ok=True)
    records = []
    with tempfile.TemporaryDirectory(dir=OUT,prefix="modular-catalog-") as directory:
        root = Path(directory)
        project = root / "project"
        project.mkdir()
        reference = root / "original-forge"
        shutil.copytree(ROOT / "src/frozen/forge", reference / "forge")
        for row in ROWS:
            target = safe_path(project,row["path"])
            target.parent.mkdir(parents=True,exist_ok=True)
            materialize(CATALOG,row,target,cache)
        helper = (project / ROWS[0]["path"]).read_bytes().decode("utf-8")
        parents = MODULE.split(".")[:-1]
        modules = [{"name":".".join(parents[:i]),"kind":"namespace"} for i in range(1,len(parents)+1)]
        modules.append({"name":MODULE,"kind":"module","source":helper})
        for name,row in zip(("center","center-plain"),ROWS[1:],strict=True):
            reference_result = subprocess.run([sys.executable,"-I","-c",SCRIPT,str(reference),str(project),row["path"]],
                check=True,capture_output=True,encoding="utf-8",timeout=120)
            ir = json.loads(reference_result.stdout)
            entry = (project / row["path"]).read_bytes().decode("utf-8")
            records.append({"name":name,"entry_path":row["path"],"entry_source":entry,"modules":modules,
                            "source_bytes":len(entry.encode())+len(helper.encode()),"expected_ir":ir})
            print("Independent modular CPython reference:",name,"source_bytes",records[-1]["source_bytes"],
                  "IR JSON bytes",len(reference_result.stdout.encode()))
    output = OUT / "project-catalog-input.json"
    output.write_text(json.dumps({"catalog":CATALOG,"forge_revision":FORGE_REVISION,"blobs":ROWS,"cases":records},
                                 ensure_ascii=False,separators=(",",":")),encoding="utf-8")
    return output


def verify(report, identity):
    data = json.loads((OUT / "project-catalog-input.json").read_text(encoding="utf-8"))
    if (report["scope"] != "actual modular catalog source IR; no CAD"
            or report["guest_sha256"] != identity["guest_sha256"]
            or report["runtime_revision"] != identity["runtime_revision"]
            or report["forge_revision"] != FORGE_REVISION
            or report["catalog"] != data["catalog"]):
        raise ValueError("Invalid modular catalog report identity")
    mismatch=False
    for observed,expected in zip(report["cases"],data["cases"],strict=True):
        if (observed["name"] != expected["name"] or observed["source_bytes"] != expected["source_bytes"]
                or observed["syntax"]["ok"] is not True or observed["syntax"]["files_checked"] != 2
                or observed["result"]["ok"] is not True):
            raise ValueError("Modular catalog validation metadata mismatch: " + observed["name"])
        if observed["result"]["ir"] != expected["expected_ir"]:
            mismatch=True
            differences=list(_differences(expected["expected_ir"],observed["result"]["ir"],"$"))
            print("Exact modular IR mismatch:",observed["name"],"count",len(differences))
            for path,a,b in differences[:24]:
                print("IR difference",path,"CPython",repr(a)[:300],"WASM",repr(b)[:300])
        else:
            print("Exact modular IR parity:",observed["name"],"source",observed["source_bytes"],
                  "wire",observed["wire_bytes"],"fuel",observed["fuel_used"],"ms",observed["milliseconds"])
    if mismatch:
        raise ValueError("Modular catalog CPython/WASM IR mismatch; details above")


def _differences(a,b,path):
    if a==b:
        return
    if isinstance(a,dict) and isinstance(b,dict):
        for key in sorted(a.keys() | b.keys()):
            if key not in a or key not in b:
                yield path+"."+key,a.get(key,"<absent>"),b.get(key,"<absent>")
            else:
                yield from _differences(a[key],b[key],path+"."+key)
    elif isinstance(a,list) and isinstance(b,list) and len(a)==len(b):
        for index,(x,y) in enumerate(zip(a,b)):
            yield from _differences(x,y,path+f"[{index}]")
    else:
        yield path,a,b
