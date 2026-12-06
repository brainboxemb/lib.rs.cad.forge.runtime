"""Use real Git trees for the cheap narrative gate, never mock a successful diff."""

import json
import subprocess
import tempfile
import unittest
from pathlib import Path

from buildctl.change_scope import is_narrative_only, select_profile


class ChangeScopeTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.git("init", "-q")
        self.git("config", "user.email", "fixture@example.invalid")
        self.git("config", "user.name", "Fixture")
        self.write("README.md", "initial")
        self.write("src/lib.rs", "// initial")
        self.write("docs/plan.md", "initial")
        self.base = self.commit()

    def git(self, *args):
        return subprocess.check_output(
            ["git", *args], cwd=self.root, text=True, stderr=subprocess.DEVNULL
        ).strip()

    def write(self, name, content):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")

    def commit(self):
        self.git("add", "-A")
        self.git("commit", "-qm", "fixture", "--allow-empty")
        return self.git("rev-parse", "HEAD")

    def test_existing_narrative_and_new_numbered_change(self):
        self.write("docs/plan.md", "new")
        self.write("docs/changes/0001-fixture.md", "new")
        self.write("docs/changes/README.md", "index")
        self.write("docs/ci_performance.md", "measured")
        self.commit()
        self.assertTrue(is_narrative_only(self.root, self.base))
        config = {"default_profile": "fast", "extended_profile": "extended"}
        for profile in config.values():
            self.assertEqual(
                select_profile(config, profile, "", "", None, self.root, self.base),
                "plan",
            )
        self.assertEqual(
            select_profile(config, "fast", "fast", "", None, self.root, self.base),
            "fast",
        )
        self.assertEqual(
            select_profile(config, "mcp-ui", "", "", None, self.root, self.base),
            "mcp-ui",
        )
        self.assertEqual(
            select_profile(
                config, "fast", "", "ubuntu-latest", None, self.root, self.base
            ),
            "fast",
        )

    def test_mixed_code_or_package_inputs_require_normal_gate(self):
        for name in (
            "src/lib.rs",
            "ci.yml",
            "build.yml",
            "Cargo.lock",
            "docs/developer_manual.md",
            "docs/release_policy.md",
            ".cargo/config.toml",
            "runtime/sources.json",
            "patches/rustpython/portable.json",
            "docs/release.md",
            "NOTICE.md",
            "LICENSES/example.md",
            "docs/changes/generated.json",
            ".github/workflows/ci.yml",
        ):
            with self.subTest(name=name):
                self.git("reset", "--hard", self.base)
                self.write("README.md", "changed")
                self.write(name, "new")
                self.commit()
                self.assertFalse(is_narrative_only(self.root, self.base))

    def test_cbpf_metadata_selects_one_gate_without_downgrading_promotion(self):
        old, new = "a" * 40, "b" * 40
        source = {
            "schema": 1,
            "stdlib": {"commit": "c" * 40},
            "forge": {
                "repo": "brainboxemb/lib.py.cad.cbpf",
                "commit": old,
                "step": "step0107",
                "files": [{"target": "cbpf/__init__.py"}],
                "fixtures": [],
            },
        }
        replay = {
            "schema": 1,
            "repo": source["forge"]["repo"],
            "commit": old,
            "cases": [
                {
                    "name": "box",
                    "files": [
                        {
                            "path": "examples/box/connector-fixture.json",
                            "blob": "c" * 40,
                            "bytes": 10,
                        }
                    ],
                }
            ],
        }
        license_status = {
            "forge_dev": {
                "revision": old,
                "license": "UNKNOWN",
                "redistribution_approved": False,
            }
        }
        paths = (
            "runtime/sources.json",
            "runtime/execution-replay.json",
            "LICENSES/source-status.json",
        )
        for path, data in zip(paths, (source, replay, license_status), strict=True):
            self.write(path, json.dumps(data))
        base = self.commit()
        source["forge"]["commit"] = new
        source["forge"]["step"] = "step0108"
        replay["commit"] = new
        license_status["forge_dev"]["revision"] = new
        config = {
            "default_profile": "fast",
            "extended_profile": "extended",
            "profiles": {"cbpf-update": {}},
        }
        for path, data in zip(paths, (source, replay, license_status), strict=True):
            self.write(path, json.dumps(data))
        self.commit()
        self.assertEqual(
            select_profile(config, "fast", "", "", None, self.root, base),
            "cbpf-update",
        )
        self.assertEqual(
            select_profile(config, "extended", "", "", None, self.root, base),
            "extended",
        )
        self.assertEqual(
            select_profile(config, "fast", "fast", "", None, self.root, base),
            "fast",
        )
        for incompatible in ("stdlib", "trace", "runtime_code"):
            with self.subTest(incompatible=incompatible):
                self.git("reset", "--soft", base)
                if incompatible == "stdlib":
                    self.write(
                        paths[0], json.dumps(dict(source, stdlib={"commit": new}))
                    )
                elif incompatible == "trace":
                    replay["cases"][0]["files"][0]["blob"] = "d" * 40
                    self.write(paths[1], json.dumps(replay))
                else:
                    self.write("src/lib.rs", "// changed")
                self.commit()
                self.assertEqual(
                    select_profile(config, "fast", "", "", None, self.root, base),
                    "extended",
                )
                self.git("reset", "--soft", base)
                self.git("checkout", base, "--", "src/lib.rs")
                replay["cases"][0]["files"][0]["blob"] = "c" * 40
                for path, data in zip(
                    paths, (source, replay, license_status), strict=True
                ):
                    self.write(path, json.dumps(data))
                self.commit()

    def test_unknown_stale_empty_deleted_or_mode_changed_refused(self):
        for base in ("", "0" * 40, "a" * 40, "HEAD"):
            self.assertFalse(is_narrative_only(self.root, base))
        self.commit()
        self.assertFalse(is_narrative_only(self.root, self.base))
        recent = self.git("rev-parse", "HEAD")
        self.write("README.md", "new")
        self.commit()
        self.assertFalse(is_narrative_only(self.root, self.base))
        self.assertTrue(is_narrative_only(self.root, recent))
        self.git("reset", "--hard", self.base)
        (self.root / "README.md").unlink()
        self.commit()
        self.assertFalse(is_narrative_only(self.root, self.base))
        self.git("reset", "--hard", self.base)
        self.git("update-index", "--chmod=+x", "README.md")
        self.git("commit", "-qm", "mode change")
        self.assertFalse(is_narrative_only(self.root, self.base))
