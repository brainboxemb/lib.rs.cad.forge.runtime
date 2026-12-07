from unittest import TestCase

from buildctl.wasm_exports import (
    ABI,
    SOURCE_ABI,
    SOURCE_CHECK_ABI,
    UNIFIED_ABI,
    _u32,
    restrict_exports,
)

HEADER = b"\x00asm\x01\x00\x00\x00"


def section(kind, payload):
    return bytes([kind]) + _u32(len(payload)) + payload


def exports(entries):
    payload = _u32(len(entries))
    for name, kind, index in entries:
        name = name.encode("utf-8")
        payload += _u32(len(name)) + name + bytes([kind]) + _u32(index)
    return section(7, payload)


class WasmExportTests(TestCase):
    def test_only_export_section_changes(self):
        required = [(name, kind, i) for i, (name, kind) in enumerate(ABI.items())]
        before = section(1, b"opaque-type-section")
        after = section(10, b"opaque-code-section")
        raw = HEADER + before + exports(required + [("lzma_alloc", 0, 9)]) + after
        restricted, inventory = restrict_exports(raw)
        self.assertEqual(restricted, HEADER + before + exports(required) + after)
        self.assertEqual(len(inventory), 5)
        self.assertEqual(restrict_exports(restricted)[0], restricted)

    def test_rejects_unknown_missing_duplicate_and_truncated(self):
        required = [(name, kind, i) for i, (name, kind) in enumerate(ABI.items())]
        for raw in [
            HEADER + exports(required + [("other", 0, 9)]),
            HEADER + exports(required + [("lzma_global", 3, 0)]),
            HEADER + exports(required + [required[0]]),
            HEADER + exports(required[:-1]),
            HEADER + exports(required)[:-1],
            HEADER + exports(required) + exports(required),
            HEADER,
            HEADER + bytes([7]) + b"\x80",
        ]:
            with self.subTest(raw=raw):
                with self.assertRaises(ValueError):
                    restrict_exports(raw)

    def test_source_mode_has_separate_exact_exports(self):
        required = [
            (name, kind, i) for i, (name, kind) in enumerate(SOURCE_ABI.items())
        ]
        raw = HEADER + exports(required + [("lzma_alloc", 0, 9)])
        self.assertEqual(
            restrict_exports(raw, source_input=True)[0], HEADER + exports(required)
        )
        with self.assertRaises(ValueError):
            restrict_exports(raw)
        with self.assertRaises(ValueError):
            restrict_exports(
                HEADER + exports(required + [("forge_fixed_fixture", 0, 10)]),
                source_input=True,
            )

    def test_syntax_export_is_exclusive_to_zero_import_source_gate(self):
        required = [
            (name, kind, i) for i, (name, kind) in enumerate(SOURCE_CHECK_ABI.items())
        ]
        raw = HEADER + exports(required)
        self.assertEqual(
            restrict_exports(raw, source_input=True, source_check=True)[0], raw
        )
        with self.assertRaises(ValueError):
            restrict_exports(raw, source_input=True)
        with self.assertRaises(ValueError):
            restrict_exports(raw, source_check=True)
        with self.assertRaises(ValueError):
            restrict_exports(
                HEADER + exports([r for r in required if r[0] != "forge_source_check"]),
                source_input=True,
                source_check=True,
            )

    def test_unified_exports_require_explicit_abi(self):
        required = [
            (name, kind, i) for i, (name, kind) in enumerate(UNIFIED_ABI.items())
        ]
        raw = HEADER + exports(required)
        options = dict(source_input=True, transport=True, project=True)
        self.assertEqual(restrict_exports(raw, unified=True, **options)[0], raw)
        with self.assertRaises(ValueError):
            restrict_exports(raw, **options)
        with self.assertRaises(ValueError):
            restrict_exports(raw, unified=True)
        with self.assertRaises(ValueError):
            restrict_exports(
                HEADER + exports(required[:-1]), unified=True, **options
            )
