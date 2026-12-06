"""Retain unchanged generated build inputs without trusting their timestamps."""

import shutil
from pathlib import Path


def sync_tree(source: Path, destination: Path) -> bool:
    """Replace a generated directory only when its verified contents differ.

    Return True when copied. Compare actual file bytes and directory names,
    not timestamps; reject links and special files. Caller owns exclusive
    access to the build directories, as with the previous full-copy route.
    """
    src = source.resolve()
    dst = destination.resolve()
    if src == dst or src in dst.parents or dst in src.parents:
        raise ValueError("Overlapping generated source directories")
    expected = _tree(source)
    if destination.exists() or destination.is_symlink() or destination.is_junction():
        if _tree(destination) == expected:
            return False
        shutil.rmtree(destination)
    # A content change must invalidate Cargo even when the source has an
    # old/restored mtime. Fresh copies deliberately do not preserve file mtimes.
    shutil.copytree(source, destination, copy_function=shutil.copy)
    return True


def _tree(root: Path) -> dict:
    entries = {}
    pending = [root]
    while pending:
        path = pending.pop()
        if path.is_symlink() or path.is_junction():
            raise ValueError(f"Link in generated source tree: {path.name}")
        relative = path.relative_to(root).as_posix()
        if path.is_dir():
            entries[relative] = None
            pending.extend(path.iterdir())
        elif path.is_file() and path != root:
            entries[relative] = path.read_bytes()
        else:
            raise ValueError(f"Invalid generated source tree entry: {path.name}")
    return entries
