"""Host-side expectations, independently specified by the native diagnostic contract."""

import json
import subprocess
import sys
from pathlib import Path


def cases(root: Path) -> list[dict]:
    """Return the fixed syntax and runtime diagnostic test cases."""
    rows = []
    for name, source, code, line in (
        (
            "syntax_unclosed",
            "from forge import Box\nmodel = Box(\n",
            "MODEL_SYNTAX_ERROR",
            2,
        ),
        (
            "missing_symbol",
            "from forge import MissingSymbol\n",
            "API_SYMBOL_UNAVAILABLE",
            1,
        ),
        (
            "execution_error",
            "raise RuntimeError('failed')\n",
            "MODEL_EXECUTION_ERROR",
            1,
        ),
        (
            "invalid_dimension",
            "from forge import Box\nmodel = Box(0,2,3)\n",
            "INVALID_DIMENSION",
            2,
        ),
        (
            "parameter_reassignment",
            "from forge import Box\nwidth_mm=60\nwidth_mm=40\nmodel=Box(width_mm,40,10)\n",
            "PARAMETER_REASSIGNMENT",
            3,
        ),
    ):
        rows.append(
            {
                "name": name,
                "source": source,
                "kind": "diagnostic",
                "expected": {"code": code, "line": line, "path": "<bundled>"},
            }
        )
    ast = root / "tests/fixtures/source_locations.py"
    expected = json.loads(
        subprocess.check_output([sys.executable, "-I", str(ast)], text=True, timeout=30)
    )
    if expected != {
        "syntax_unclosed": ["document://test/model.py", 2],
        "syntax_invalid": ["document://test/model.py", 3],
        "plain_ast": [2],
        "generated_ast": [2],
        "nested_ast": [4, 3],
    }:
        raise ValueError("Independent CPython AST contract changed")
    rows.append(
        {
            "name": "raw_ast_locations",
            "source": ast.read_text(encoding="utf-8"),
            "kind": "ast",
            "expected": expected,
        }
    )
    rows.append(
        {
            "name": "unicode_output",
            "kind": "unicode",
            "source": "from forge import Box\nprint('café — 日本語 🧪')\nwidth_mm=20\nmodel=Box(width_mm,10,5)\n",
            "expected": {"log": "café — 日本語 🧪", "parameter": "width_mm"},
        }
    )
    rows.append(
        {
            "name": "bounded_output",
            "kind": "output",
            "source": "from forge import Box\nprint('x' * 17000)\nmodel=Box(20,10,5)\n",
            "expected": {"length": 16384, "truncated": True},
        }
    )
    return rows
