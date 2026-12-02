"""Ensure the upstream experiment compares known CPython locations."""
import json
from pathlib import Path
import subprocess
import sys
import unittest


class SourceLocationTests(unittest.TestCase):
    def test_reference_contract(self):
        path = Path(__file__).parent / "fixtures/source_locations.py"
        result = json.loads(subprocess.check_output([sys.executable, str(path)], text=True))
        self.assertEqual(result["syntax_unclosed"], ["document://test/model.py", 2])
        self.assertEqual(result["syntax_invalid"], ["document://test/model.py", 3])
        self.assertEqual(result["plain_ast"], [2])
        self.assertEqual(result["generated_ast"], [2])
        self.assertEqual(result["nested_ast"], [4, 3])
