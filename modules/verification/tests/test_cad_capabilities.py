"""The grant/schema comparison denies drift rather than treating metadata as permission."""

import copy
import unittest

from buildctl.cad_capabilities import verify_record


class CadCapabilityTests(unittest.TestCase):
    def test_literal_creation_subset(self):
        def ref(name):
            return {"$ref": "#/$defs/" + name}

        row = {
            "effect": "create_body",
            "variants": [{"radius": "length", "center": "point"}],
        }
        schema = [
            {
                "id": "solid.sphere",
                "input": {
                    "additionalProperties": False,
                    "properties": {
                        "operation": ref("Operation"),
                        "body_name": {"type": ["string", "null"]},
                        "radius": {"anyOf": [ref("LengthExpr"), {"type": "null"}]},
                        "center": ref("PointExpr3"),
                    },
                    "$defs": {
                        "Operation": {"enum": ["new", "cut"]},
                        "LengthExpr": {
                            "anyOf": [
                                {
                                    "type": "number",
                                    "exclusiveMinimum": -1e9,
                                    "exclusiveMaximum": 1e9,
                                }
                            ]
                        },
                        "PointExpr3": {
                            "anyOf": [
                                {
                                    "type": "array",
                                    "minItems": 3,
                                    "maxItems": 3,
                                    "items": ref("LengthExpr"),
                                }
                            ]
                        },
                    },
                },
                "output": {
                    "required": [
                        "bodies",
                        "created_bodies",
                        "changed_bodies",
                        "removed_bodies",
                    ],
                    "properties": {
                        name: {"type": "array", "items": {"type": "string"}}
                        for name in (
                            "bodies",
                            "created_bodies",
                            "changed_bodies",
                            "removed_bodies",
                        )
                    },
                },
            }
        ]
        verify_record("solid.sphere", row, schema)
        for variant in (
            {"radius": "expression", "center": "point"},
            {"unknown": "length"},
        ):
            with self.assertRaises(ValueError):
                verify_record("solid.sphere", dict(row, variants=[variant]), schema)
        missing = copy.deepcopy(schema)
        missing[0]["input"] = None
        with self.assertRaises(ValueError):
            verify_record("solid.sphere", row, missing)
        missing = copy.deepcopy(schema)
        missing[0]["output"]["required"].remove("removed_bodies")
        with self.assertRaises(ValueError):
            verify_record("solid.sphere", row, missing)
        with self.assertRaises(ValueError):
            verify_record("solid.box", row, schema)

    def test_numeric_parameter_schema_and_reference_evidence(self):
        grant = {
            "effect": "create_parameter",
            "variants": [{"name": "identifier", "expression": "length", "unit": "mm"}],
        }
        numeric = {"type": ["number", "null"]}
        schema = [
            {
                "id": "parameters.add",
                "input": {
                    "additionalProperties": False,
                    "required": ["name"],
                    "properties": {
                        "name": {"type": "string"},
                        "expression": {"type": ["number", "string", "null"]},
                        "unit": {"type": ["string", "null"]},
                    },
                    "anyOf": [
                        {
                            "required": ["expression"],
                            "properties": {
                                "expression": {"type": ["number", "string"]}
                            },
                        }
                    ],
                },
                "output": {
                    "required": ["name"],
                    "properties": {"name": {"type": "string"}},
                    "anyOf": [
                        {
                            "required": ["unit", "value", "display_value"],
                            "properties": {
                                "unit": {"type": ["string", "null"]},
                                "value": numeric,
                                "display_value": numeric,
                            },
                        }
                    ],
                },
            }
        ]
        verify_record("parameters.add", grant, schema)
        for key in ("input", "output"):
            broken = copy.deepcopy(schema)
            broken[0][key]["anyOf"] = []
            with self.assertRaises(ValueError):
                verify_record("parameters.add", grant, broken)
        with self.assertRaises(ValueError):
            verify_record("parameters.add", dict(grant, variants=[{}]), schema)
