"""Independent evidence checks for the shared named source qualification."""

import copy
import unittest

from buildctl.staged_source import LENGTH_COUNTS, NAMED_CASES, verify_named


class NamedSourceTests(unittest.TestCase):
    def test_requires_exact_cases_traces_and_no_publication(self):
        rows = []
        for name, (
            failure,
            calls,
            delivered,
            trace,
            bodies,
            volumes,
        ) in NAMED_CASES.items():
            guest = {"ok": failure is None}
            if failure is None:
                guest.update(
                    bodies=bodies, volumes_mm3=volumes, native_calls=len(trace) - 1
                )
            rows.append(
                dict(
                    name=name,
                    failure=failure,
                    calls=calls,
                    delivered=delivered,
                    trace=trace,
                    guest=guest,
                    finished=failure is None,
                    publication=False,
                )
            )
            if name in LENGTH_COUNTS:
                rows[-1]["parameter_count"] = LENGTH_COUNTS[name]
        proof = dict(named_cases=rows, named_backend_mismatch_denied=True)
        self.assertTrue(verify_named(proof))
        for index, key, value in [
            (0, "publication", True),
            (1, "trace", []),
            (2, "calls", 1),
            (3, "failure", None),
            (4, "delivered", 1),
            (6, "finished", True),
            (8, "guest", {"ok": True}),
        ]:
            changed = copy.deepcopy(proof)
            changed["named_cases"][index][key] = value
            self.assertFalse(verify_named(changed))
        self.assertFalse(verify_named(dict(proof, named_backend_mismatch_denied=False)))
        self.assertFalse(verify_named(dict(proof, named_cases=rows[:-1])))
