"""Restrict the experimental WASM export table; never alter code or imports."""

ABI = {
    "memory": 2,
    "forge_fixed_fixture": 0,
    "forge_fixed_result_len": 0,
    "forge_fixed_result_ptr": 0,
}


SOURCE_ABI = {name: kind for name, kind in ABI.items() if name != "forge_fixed_fixture"}
SOURCE_ABI.update(forge_source_prepare=0, forge_source_run=0)
SOURCE_CHECK_ABI = dict(SOURCE_ABI, forge_source_check=0)
TRANSPORT_ABI = dict(SOURCE_ABI, forge_transport_configure=0)
PROJECT_RUN_ABI = dict(TRANSPORT_ABI, forge_project_prepare=0, forge_project_run=0)
PROJECT_CHECK_ABI = dict(
    SOURCE_CHECK_ABI,
    forge_project_prepare=0,
    forge_project_run=0,
    forge_project_check=0,
)

UNIFIED_ABI = dict(
    PROJECT_RUN_ABI,
    forge_source_check=0,
    forge_source_validate=0,
    forge_project_check=0,
    forge_project_validate=0,
)


def restrict_exports(
    raw: bytes,
    *,
    source_input: bool = False,
    source_check: bool = False,
    transport: bool = False,
    project: bool = False,
    unified: bool = False,
) -> tuple[bytes, list[dict]]:
    """Restrict a core WASM module to the requested export and import contract."""
    if unified and not (source_input and transport and project and not source_check):
        raise ValueError("Unified candidate requires project execution ABI")
    if source_check and not source_input:
        raise ValueError("Syntax check requires source input")
    if transport and (not source_input or source_check):
        raise ValueError("Transport candidate requires execution source ABI")
    if project and (not source_input or not (source_check or transport)):
        raise ValueError("Project input requires validation or negotiated execution")
    allowed = (
        UNIFIED_ABI
        if unified
        else PROJECT_RUN_ABI
        if project and transport
        else PROJECT_CHECK_ABI
        if project
        else TRANSPORT_ABI
        if transport
        else SOURCE_CHECK_ABI
        if source_check
        else SOURCE_ABI
        if source_input
        else ABI
    )
    if raw[:8] != b"\x00asm\x01\x00\x00\x00":
        raise ValueError("Expected core WASM version 1")
    out = bytearray(raw[:8])
    cursor = 8
    inventory = []
    found = False
    while cursor < len(raw):
        start = cursor
        kind = raw[cursor]
        size, cursor = _read_u32(raw, cursor + 1)
        end = cursor + size
        if end > len(raw):
            raise ValueError("Truncated WASM section")
        if kind != 7:
            out.extend(raw[start:end])
        else:
            if found:
                raise ValueError("Duplicate export section")
            found = True
            section, inventory = _export_section(raw[cursor:end], allowed)
            out.extend(bytes([7]) + _u32(len(section)) + section)
        cursor = end
    if not found:
        raise ValueError("Missing export section")
    return bytes(out), inventory


def _export_section(data: bytes, allowed: dict) -> tuple[bytes, list[dict]]:
    count, pos = _read_u32(data, 0)
    kept = []
    names = set()
    inventory = []
    for _ in range(count):
        start = pos
        size, pos = _read_u32(data, pos)
        end = pos + size
        if end >= len(data):
            raise ValueError("Truncated WASM export")
        name = data[pos:end].decode("utf-8")
        kind = data[end]
        index, pos = _read_u32(data, end + 1)
        if name in names:
            raise ValueError("Duplicate export name")
        names.add(name)
        inventory.append({"name": name, "kind": kind, "index": index})
        if name in allowed and allowed[name] == kind:
            kept.append(data[start:pos])
        # The pinned xz-sys graph emits 114 extra lzma_* function exports.
        # Remove that specific namespace, never permit new ABI entries.
        elif not (kind == 0 and name.startswith("lzma_")):
            raise ValueError(f"Unexpected raw export: {name}")
    if pos != len(data) or not allowed.keys() <= names or len(kept) != len(allowed):
        raise ValueError("Invalid export inventory")
    return _u32(len(kept)) + b"".join(kept), inventory


def _read_u32(data: bytes, pos: int) -> tuple[int, int]:
    value = 0
    for shift in range(0, 35, 7):
        if pos >= len(data):
            raise ValueError("Truncated unsigned LEB128")
        byte = data[pos]
        pos += 1
        value |= (byte & 127) << shift
        if not byte & 128:
            if value > 0xFFFFFFFF:
                raise ValueError("Oversized unsigned LEB128")
            return value, pos
    raise ValueError("Oversized unsigned LEB128")


def _u32(value: int) -> bytes:
    out = bytearray()
    while value >= 128:
        out.append((value & 127) | 128)
        value >>= 7
    out.append(value)
    return bytes(out)
