"""Replay normalization uses only ordered recorded data."""

import copy
import unittest
from pathlib import Path

from buildctl.config import load, select
from buildctl.execution_replay import normalize


class ExecutionReplayTests(unittest.TestCase):
    def test_extract_exact_records(self):
        record = {
            "request": {
                "method": "tools/call",
                "id": 2,
                "params": {
                    "name": "execute",
                    "arguments": {"command": "future.example", "params": {"x": 1}},
                },
            },
            "response": {
                "id": 2,
                "result": {"content": [{"type": "text", "text": '{"ok":true}'}]},
            },
        }
        self.assertEqual(
            normalize([record]),
            [{"command": "future.example", "params": {"x": 1}, "reply": {"ok": True}}],
        )
        for bad in ("id", "name", "isError"):
            changed = copy.deepcopy(record)
            if bad == "id":
                changed["response"]["id"] = 3
            elif bad == "name":
                changed["request"]["params"]["name"] = "other"
            else:
                changed["response"]["result"]["isError"] = True
            with self.assertRaises(ValueError):
                normalize([changed])
        with self.assertRaises(ValueError):
            normalize([])

    def test_profile_is_opt_in(self):
        config = load(Path("build.yml"))
        plan = select(config, "execution-replay")
        self.assertIn("execution-replay-build", plan["actions"])
        self.assertNotIn(
            "execution-replay-build", select(config, "extended")["actions"]
        )
        self.assertNotIn("execution-replay-build", select(config, "fast")["actions"])
