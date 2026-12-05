import unittest
from pathlib import Path

from buildctl.wasm_diagnostics import cases


class FixedDiagnosticTests(unittest.TestCase):
    def test_exact_independent_contract(self):
        rows = cases(Path("."))
        self.assertEqual(len(rows), 8)
        self.assertEqual(len({row["name"] for row in rows}), 8)
        self.assertEqual(
            [row["expected"]["line"] for row in rows if row["kind"] == "diagnostic"],
            [2, 1, 1, 2, 3],
        )
        self.assertEqual(rows[5]["expected"]["nested_ast"], [4, 3])
        self.assertEqual(rows[7]["expected"], {"length": 16384, "truncated": True})
