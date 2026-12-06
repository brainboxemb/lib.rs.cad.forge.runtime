"""In-memory import adapter for the validated project-source candidate.

No path lookup, filesystem loader, extra host imports or CAD policy.
Only Rust-validated canonical records are supplied by the project validation guest entry.
"""
import json
import sys
import _imp
from _frozen_importlib import ModuleSpec

from .runner import run


class _MemoryLoader:
    def __init__(self, record, filename):
        self.record = record
        self.filename = filename

    def create_module(self, spec):
        return None

    def exec_module(self, module):
        module.__file__ = self.filename
        if self.record["kind"] != "namespace":
            code = compile(self.record["source"], self.filename, "exec")
            exec(code, module.__dict__)


class _ProjectFinder:
    def __init__(self, records):
        self.records = {record["name"]: record for record in records}

    def find_spec(self, fullname, path=None, target=None):
        record = self.records.get(fullname)
        if record is None:
            return None
        kind = record["kind"]
        filename = None
        if kind != "namespace":
            suffix = "/__init__.py" if kind == "package" else ".py"
            filename = "document://project/" + fullname.replace(".", "/") + suffix
        return ModuleSpec(fullname, _MemoryLoader(record, filename),
                          origin=filename, is_package=kind != "module")


def run_project(canonical, execute_model):
    bundle = json.loads(canonical)
    records = bundle["modules"]
    roots = {record["name"].split(".")[0] for record in records}
    # Rust already rejects frozen roots from the pinned inventory. Also check
    # actual VM builtin/frozen roots before installing the finder.
    if any(root in sys.builtin_module_names or root in sys.modules
           or _imp.is_builtin(root) or _imp.is_frozen(root) for root in roots):
        return json.dumps({"ok": False, "diagnostic": {
            "code": "PROJECT_MODULE_CONFLICT", "message": "Project module shadows trusted VM module",
            "phase": "model_load"}, "log": {"text": "", "truncated": False}})
    finder = _ProjectFinder(records)
    sys.meta_path.insert(0, finder)
    try:
        entry = bundle["entry"]
        return run(entry["source"], "document://project/" + entry["path"], execute_model)
    finally:
        if finder in sys.meta_path:
            sys.meta_path.remove(finder)
