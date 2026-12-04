"""The grant/schema comparison denies drift rather than treating metadata as permission."""
import copy
import unittest

from buildctl.cad_capabilities import verify_record


class CadCapabilityTests(unittest.TestCase):
    def test_literal_creation_subset(self):
        ref = lambda name: {"$ref": "#/$defs/" + name}
        row = {"effect": "create_body", "operations": ["new"], "variants": [{"radius": "length", "center": "point"}]}
        schema = [{"id": "solid.sphere", "input": {
            "additionalProperties": False,
            "properties": {"operation": ref("Operation"), "body_name": {"type": ["string", "null"]},
                           "radius": {"anyOf": [ref("LengthExpr"), {"type": "null"}]},
                           "center": ref("PointExpr3")},
            "$defs": {"Operation": {"enum": ["new", "cut"]},
                      "LengthExpr": {"anyOf": [{"type": "number", "exclusiveMinimum": -1e9,
                                                 "exclusiveMaximum": 1e9}]},
                      "PointExpr3": {"anyOf": [{"type": "array", "minItems": 3, "maxItems": 3,
                                                "items": ref("LengthExpr")}]}},
        }, "output": {"required": ["bodies", "created_bodies", "changed_bodies", "removed_bodies"],
                      "properties": {name: {"type": "array", "items": {"type": "string"}}
                                     for name in ("bodies", "created_bodies", "changed_bodies", "removed_bodies")}}}]
        verify_record("solid.sphere", row, schema)
        with self.assertRaises(ValueError):
            verify_record("solid.sphere", dict(row, operations=["new", "cut"]), schema)
        for variant in ({"radius": "expression", "center": "point"}, {"unknown": "length"}):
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
        grant = {"effect": "create_parameter", "variants": [
            {"name": "identifier", "expression": "length", "unit": "mm"}]}
        numeric = {"type": ["number", "null"]}
        schema = [{"id": "parameters.add", "input": {
            "additionalProperties": False, "required": ["name"],
            "properties": {"name": {"type": "string"},
                           "expression": {"type": ["number", "string", "null"]},
                           "unit": {"type": ["string", "null"]}},
            "anyOf": [{"required": ["expression"],
                       "properties": {"expression": {"type": ["number", "string"]}}}],
        }, "output": {"required": ["name"], "properties": {"name": {"type": "string"}},
                      "anyOf": [{"required": ["unit", "value", "display_value"],
                                 "properties": {"unit": {"type": ["string", "null"]},
                                                "value": numeric, "display_value": numeric}}]}}]
        verify_record("parameters.add", grant, schema)
        for key in ("input", "output"):
            broken = copy.deepcopy(schema)
            broken[0][key]["anyOf"] = []
            with self.assertRaises(ValueError):
                verify_record("parameters.add", grant, broken)
        with self.assertRaises(ValueError):
            verify_record("parameters.add", dict(grant, variants=[{}]), schema)

    def test_explicit_tool_consumption_requires_native_target_and_boolean(self):
        ref = lambda name: {"$ref": "#/$defs/" + name}
        inventories = ("bodies", "created_bodies", "changed_bodies", "removed_bodies")
        row = {"effect": "consume_tool", "variants": [
            {"operation": "boolean_operation", "target": "owned_body",
             "tools": "single_owned_tool", "keep_tools": "false"}]}
        schema = [{"id": "solid.combine", "input": {
            "additionalProperties": False, "required": ["target", "tools"],
            "properties": {"target": {"type": "string"}, "tools": {"anyOf": [
                {"type": "string"}, {"type": "array", "items": {"type": "string"},
                                     "minItems": 1, "maxItems": 100}]},
                "operation": ref("CombineOperation"), "keep_tools": {"type": ["boolean", "null"]}},
            "$defs": {"CombineOperation": {"enum": ["join", "cut", "intersect"]}},
        }, "output": {"required": list(inventories),
                      "properties": {name: {"type": "array", "items": {"type": "string"}}
                                     for name in inventories}}}]
        verify_record("solid.combine", row, schema)
        for key in ("tools", "keep_tools", "target"):
            broken = copy.deepcopy(schema)
            broken[0]["input"]["properties"][key] = {"type": "number"}
            with self.assertRaises(ValueError):
                verify_record("solid.combine", row, broken)
