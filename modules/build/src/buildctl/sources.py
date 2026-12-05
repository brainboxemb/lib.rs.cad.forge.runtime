"""Materialize exact portable source blobs; never patch Forge itself."""

import ast
import errno
import hashlib
import http.client
import json
import shutil
import tempfile
import time
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path, PurePosixPath

from .generated import sync_tree


def prepare(root: Path, config: dict, evidence: Path) -> None:
    """Materialize verified frozen sources and record all applied compatibility patches."""
    manifest = json.loads((root / config["inventory"]).read_text(encoding="utf-8"))
    patches = json.loads((root / config["patches"]).read_text(encoding="utf-8"))
    destination = safe_path(root, config["destination"])
    cache = root / ".cache/python-sources"
    cache.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=root / "src", prefix="frozen-") as directory:
        stage = Path(directory)
        items, names = [], set()
        for group in ("stdlib", "forge"):
            for row in manifest[group]["files"]:
                target = safe_path(stage, row["target"])
                if row["target"] in names:
                    raise ValueError("Duplicate frozen source target")
                names.add(row["target"])
                target.parent.mkdir(parents=True, exist_ok=True)
                items.append((manifest[group], row, target))
        with ThreadPoolExecutor(max_workers=8) as pool:
            list(pool.map(lambda item: materialize(*item, cache), items))
        patched = []
        for row in patches:
            path = safe_path(stage, row["path"])
            data = patch_bytes(path.read_bytes(), row)
            path.write_bytes(data)
            patched.append(
                {
                    "path": row["path"],
                    "original_blob": row["blob"],
                    "sha256": hashlib.sha256(data).hexdigest(),
                }
            )
        shutil.copytree(
            root / "python/_forge_runtime",
            stage / "_forge_runtime",
            ignore=shutil.ignore_patterns("__pycache__", "*.pyc"),
        )
        records = [
            {
                "path": p.relative_to(stage).as_posix(),
                "sha256": hashlib.sha256(p.read_bytes()).hexdigest(),
            }
            for p in sorted(stage.rglob("*.py"))
        ]
        sync_tree(stage, destination)
    evidence.write_text(
        json.dumps(
            {
                "forge": manifest["forge"]["commit"],
                "stdlib": manifest["stdlib"]["commit"],
                "forge_step": manifest["forge"]["step"],
                "forge_package_version": manifest["forge"]["package_version"],
                "files": records,
                "patches": patched,
            },
            indent=2,
        ),
        encoding="utf-8",
    )


def git_blob(data: bytes) -> str:
    """Compute the Git blob identity of the supplied bytes."""
    return hashlib.sha1(f"blob {len(data)}\0".encode() + data).hexdigest()


def safe_path(root: Path, target: str) -> Path:
    """Resolve a safe relative source path within its owning directory."""
    relative = PurePosixPath(target)
    if (
        not relative.parts
        or relative.is_absolute()
        or ".." in relative.parts
        or "\\" in target
        or ":" in target
    ):
        raise ValueError(f"Invalid source path: {target}")
    path = root.joinpath(*relative.parts)
    if not path.resolve().is_relative_to(root.resolve()) or path.is_symlink():
        raise ValueError(f"Escaping source path: {target}")
    return path


def verify(data: bytes, row: dict) -> None:
    """Reject bytes that differ from the expected size or Git blob identity."""
    if len(data) != row["bytes"] or git_blob(data) != row["blob"]:
        raise ValueError(f"Source mismatch: {row['path']}")


def patch_bytes(data: bytes, row: dict) -> bytes:
    """Apply explicit edits to an exact source blob and validate Python syntax."""
    if git_blob(data) != row["blob"]:
        raise ValueError(f"Patch source mismatch: {row['path']}")
    source = data.decode("utf-8")
    for edit in row["edits"]:
        if source.count(edit["old"]) != 1:
            raise ValueError(f"Ambiguous patch: {row['path']}")
        source = source.replace(edit["old"], edit["new"], 1)
    ast.parse(source, filename=row["path"])
    return source.encode("utf-8")


def materialize(source: dict, row: dict, target: Path, cache: Path) -> None:
    """Materialize a verified source blob using the local cache when possible."""
    blob = row["blob"]
    if len(blob) != 40 or not all(c in "0123456789abcdef" for c in blob):
        raise ValueError("Invalid blob id")
    cached = cache / blob
    data = cached.read_bytes() if cached.exists() else b""
    try:
        verify(data, row)
    except ValueError:
        url = f"https://raw.githubusercontent.com/{source['repo']}/{source['commit']}/{row['path']}"
        data = _fetch(url, row["bytes"] + 1)
        verify(data, row)
        with tempfile.NamedTemporaryFile(dir=cache, delete=False) as stream:
            temporary = Path(stream.name)
            stream.write(data)
        try:
            temporary.replace(cached)
        finally:
            temporary.unlink(missing_ok=True)
    target.write_bytes(data)


def _transient(error: BaseException) -> bool:
    if isinstance(error, urllib.error.HTTPError):
        return error.code in {408, 429, 500, 502, 503, 504}
    if isinstance(error, urllib.error.URLError):
        error = error.reason
    if isinstance(error, (ConnectionError, TimeoutError, http.client.IncompleteRead)):
        return True
    return isinstance(error, OSError) and (
        error.errno
        in {errno.ECONNRESET, errno.ECONNABORTED, errno.ECONNREFUSED, errno.ETIMEDOUT}
        or getattr(error, "winerror", None) in {10053, 10054, 10060, 10061}
    )


def _fetch(url: str, limit: int) -> bytes:
    # Only retry transport failures; content verification remains outside this loop.
    for attempt in range(3):
        try:
            with urllib.request.urlopen(url, timeout=60) as response:
                return response.read(limit)
        except (OSError, http.client.IncompleteRead) as error:
            if attempt == 2 or not _transient(error):
                raise
            time.sleep(0.5 * (2**attempt))
    raise AssertionError("unreachable")
