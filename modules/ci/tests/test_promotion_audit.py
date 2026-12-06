"""Exercise the read-only promotion audit with deterministic API fixtures."""

import copy
import unittest

from buildctl.promotion_audit import ARTIFACTS, JOBS, WORKFLOW, audit


class PromotionAuditTests(unittest.TestCase):
    def setUp(self):
        self.repo = "owner/runtime"
        self.base, self.head, self.merge = ("a" * 40, "b" * 40, "c" * 40)
        repo = {"id": 11, "full_name": self.repo}
        run = {
            "run_attempt": 1,
            "workflow_id": 12,
            "path": WORKFLOW,
            "head_branch": "dev",
            "head_sha": self.head,
            "repository": repo,
            "head_repository": repo,
            "status": "completed",
            "conclusion": "success",
            "updated_at": "2026-12-06T12:00:00Z",
        }
        jobs = [
            {
                "name": name,
                "run_id": 1,
                "status": "completed",
                "conclusion": "success",
            }
            for name in sorted(JOBS)
        ]
        artifacts = [
            {
                "id": index,
                "name": name,
                "expired": False,
                "size_in_bytes": 1,
                "digest": "sha256:" + "d" * 64,
                "workflow_run": {
                    "id": 1,
                    "head_sha": self.head,
                    "head_branch": "dev",
                    "repository_id": 11,
                    "head_repository_id": 11,
                },
            }
            for index, name in enumerate(sorted(ARTIFACTS), start=20)
        ]
        self.data = {
            f"git/commits/{self.head}": {
                "sha": self.head,
                "tree": {"sha": "e" * 40},
            },
            f"git/commits/{self.merge}": {
                "sha": self.merge,
                "tree": {"sha": "e" * 40},
                "parents": [{"sha": self.base}, {"sha": self.head}],
            },
            "actions/workflows/ci.yml": {"id": 12, "path": WORKFLOW},
            "actions/runs/1": dict(run, id=1, event="push"),
            "actions/runs/2": dict(run, id=2, event="pull_request"),
            "actions/runs/1/jobs?per_page=100": {
                "total_count": len(jobs),
                "jobs": jobs,
            },
            "actions/runs/1/artifacts?per_page=100": {
                "total_count": len(artifacts),
                "artifacts": artifacts,
            },
            "actions/runs/2/jobs?per_page=100": {
                "total_count": 1,
                "jobs": [
                    {
                        "name": "plan",
                        "run_id": 2,
                        "started_at": "2026-12-06T12:00:01Z",
                    }
                ],
            },
        }

    def check(self):
        return audit(
            lambda path: self.data[path.removeprefix(f"repos/{self.repo}/")],
            self.repo,
            self.base,
            self.head,
            self.merge,
            1,
            2,
        )

    def test_metadata_only_never_authorizes_gate(self):
        result = self.check()
        self.assertTrue(result["metadata_candidate"])
        self.assertFalse(result["gate_authorized"])
        self.assertEqual(result["artifact_ids"], [20, 21])

    def test_wrong_parents_or_tree(self):
        key = f"git/commits/{self.merge}"
        for field, value in (
            ("parents", [{"sha": self.head}, {"sha": self.base}]),
            ("tree", {"sha": "f" * 40}),
        ):
            with self.subTest(field=field):
                original = self.data[key][field]
                self.data[key][field] = value
                with self.assertRaisesRegex(ValueError, "parents or source tree"):
                    self.check()
                self.data[key][field] = original

    def test_untrusted_or_failed_run(self):
        key = "actions/runs/1"
        for field, value in (
            ("event", "pull_request"),
            ("head_repository", {"id": 99, "full_name": "fork/runtime"}),
            ("workflow_id", 99),
            ("run_attempt", 2),
            ("conclusion", "failure"),
        ):
            with self.subTest(field=field):
                original = self.data[key][field]
                self.data[key][field] = value
                with self.assertRaises(ValueError):
                    self.check()
                self.data[key][field] = original

    def test_missing_failed_or_wrong_job(self):
        key = "actions/runs/1/jobs?per_page=100"
        original = copy.deepcopy(self.data[key])
        self.data[key]["jobs"][0]["conclusion"] = "failure"
        with self.assertRaises(ValueError):
            self.check()
        self.data[key] = copy.deepcopy(original)
        self.data[key]["jobs"].pop()
        with self.assertRaises(ValueError):
            self.check()
        self.data[key] = copy.deepcopy(original)
        self.data[key]["jobs"][0]["run_id"] = 2
        with self.assertRaises(ValueError):
            self.check()

    def test_missing_expired_duplicate_or_wrong_artifact(self):
        key = "actions/runs/1/artifacts?per_page=100"
        original = copy.deepcopy(self.data[key])
        for field, value in (
            ("expired", True),
            ("digest", ""),
            ("name", original["artifacts"][1]["name"]),
            ("workflow_run", dict(original["artifacts"][0]["workflow_run"], id=2)),
        ):
            with self.subTest(field=field):
                self.data[key] = copy.deepcopy(original)
                self.data[key]["artifacts"][0][field] = value
                with self.assertRaises(ValueError):
                    self.check()
        self.data[key] = copy.deepcopy(original)
        self.data[key]["artifacts"].pop()
        with self.assertRaises(ValueError):
            self.check()

    def test_concurrent_promotion_cannot_reuse_later_evidence(self):
        self.data["actions/runs/1"]["updated_at"] = "2026-12-06T12:00:02Z"
        with self.assertRaisesRegex(ValueError, "not ready"):
            self.check()
