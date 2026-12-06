import json
import unittest
from pathlib import Path

from buildctl.references import diagnostic_names, reference_names
from buildctl.resource_canaries import FUEL, MEMORY, NAMES, fixtures, matches
from buildctl.sandbox_canaries import OPERATIONS
from buildctl.wasmtime_probe import expected_cases


class ResourceCanaryTests(unittest.TestCase):
    def test_fixed_source_syntax_and_exact_mode(self):
        rows = fixtures()
        for row in rows:
            compile(row["source"], "<resource-canary>", "exec")
        self.assertEqual(tuple(row["name"] for row in rows), NAMES)
        root = Path(__file__).resolve().parents[3]
        names = reference_names(root) + diagnostic_names(root)
        source = json.loads((root / "runtime/sources.json").read_text())["forge"]
        data = {
            "forge": source["commit"],
            "case_names": names,
            "cases": [{"name": name} for name in names],
            "capability_cases": [
                {
                    "name": "python_host_capabilities",
                    "kind": "ast",
                    "expected": {name: "denied" for name in OPERATIONS},
                }
            ],
            "resource_cases": rows,
        }
        self.assertEqual(
            expected_cases(data, True, True),
            data["cases"] + data["capability_cases"],
        )
        for capability, resource in [(False, False), (True, False), (False, True)]:
            with self.assertRaises(RuntimeError):
                expected_cases(data, capability, resource)
        rows.pop()
        with self.assertRaises(RuntimeError):
            expected_cases(data, True, True)

    def test_strict_outcomes_and_recovery(self):
        rows = [
            dict(
                name=name,
                outcome=outcome,
                prelude=True,
                recovery=True,
                fuel_limit=fuel,
                memory_limit=memory,
                timeout_ms=timeout,
                fuel_used=100,
                initial_memory_bytes=1024,
                memory_bytes=2048,
                milliseconds=100,
            )
            for name, outcome, fuel, memory, timeout in zip(
                NAMES,
                ("OutOfFuel", "Interrupt", "MemoryLimit", "RecursionError"),
                (FUEL, 2**64 - 1, FUEL, FUEL),
                (MEMORY, MEMORY, 96 * 1024 * 1024, MEMORY),
                (15000, 3000, 15000, 15000),
                strict=True,
            )
        ]
        rows[2]["denied_growth_bytes"] = 96 * 1024 * 1024 + 65536
        self.assertTrue(matches(rows, True))
        for growth in (None, 96 * 1024 * 1024, 0):
            changed = [dict(row) for row in rows]
            changed[2]["denied_growth_bytes"] = growth
            self.assertFalse(matches(changed, True))
        self.assertTrue(matches([], False))
        self.assertFalse(matches(rows, False))
        for key, value in [
            ("prelude", False),
            ("recovery", False),
            ("outcome", "Unreachable"),
            ("fuel_limit", 0),
            ("memory_bytes", MEMORY + 1),
            ("milliseconds", 100000),
        ]:
            changed = [dict(row) for row in rows]
            changed[0][key] = value
            self.assertFalse(matches(changed, True))
