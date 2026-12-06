"""Check the catalog audit distinction between raw, default and compact bytes."""

import json
import unittest

from buildctl.payload_audit import audit_model


class PayloadAuditTests(unittest.TestCase):
    def test_sizes_and_oversized_record_are_exact(self):
        params = {"nested": ["x" * 4100, 1]}
        raw = json.dumps({"answer": [1, 2]}, indent=4)
        commands = [{"command": "future.example", "params": params}]
        session = [
            {
                "request": {
                    "method": "tools/call",
                    "id": 1,
                    "params": {
                        "name": "execute",
                        "arguments": {"command": "future.example"},
                    },
                }
            },
            {
                "response": {
                    "id": 1,
                    "result": {"content": [{"type": "text", "text": raw}]},
                }
            },
        ]
        row, cases = audit_model("test", commands, session)
        self.assertEqual(row["max_default_request"], len(json.dumps(params)))
        self.assertEqual(
            row["max_compact_request"], len(json.dumps(params, separators=(",", ":")))
        )
        self.assertEqual(row["max_raw_reply"], len(raw))
        self.assertEqual(
            row["max_compact_reply"],
            len(json.dumps(json.loads(raw), separators=(",", ":"))),
        )
        self.assertEqual(row["compact_over_v1"], 1)
        self.assertEqual(json.loads(cases[0]["raw"]), params)
        self.assertEqual(cases[0]["wire_bytes"], len(cases[0]["raw"].encode("utf-8")))
