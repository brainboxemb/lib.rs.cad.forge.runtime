"""CI policy and build selection are separate and runner setup follows actions."""
from pathlib import Path
import tempfile
import unittest
import yaml

from buildctl.configuration import read_config
from buildctl.ci_support import runner_plan, write_outputs


class StructureTests(unittest.TestCase):
    def test_build_only_selects_profile(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "ci.yml").write_text("schema: 1\ndefault_profile: fast\nprofiles: {fast: {}, full: {}}\n")
            path = root / "build.yml"
            path.write_text("schema: 1\nprofile: full\n")
            self.assertEqual(read_config(path)["selected_profile"], "full")
            self.assertEqual(read_config(path)["default_profile"], "fast")
            path.write_text("schema: 1\nprofile: full\nactions: {}\n")
            with self.assertRaises(ValueError):
                read_config(path)

    def test_build_inputs_use_lf_checkout(self):
        root = Path(".")
        paths = [
            root / name for name in (
                "Cargo.lock", "Cargo.toml", "ci.yml", "build.yml",
                "runtime/sources.json", "patches/rustpython/portable.json",
                "rust-toolchain.toml",
            )
        ]
        for pattern in ("python/**/*.py", "src/**/*.rs", "modules/ci/**/*.py"):
            paths.extend(root.glob(pattern))
        for path in paths:
            with self.subTest(path=path.as_posix()):
                self.assertNotIn(b"\r\n", path.read_bytes(),
                                 "Use LF for reproducible checkout and frozen sources")

    def test_runner_plan_selects_only_relevant_resources(self):
        config = read_config(Path("build.yml"))
        base = {"profile":"plan","actions":["validate"],"matrix":[],
                "secondary_profile":"","cache_lane":"plan"}
        plan = runner_plan(Path("."), config, base)
        self.assertFalse(plan["rust_enabled"])
        self.assertEqual(plan["cache_paths"], [])
        self.assertEqual(plan["artifact_paths"], [])
        self.assertIn("build/", plan["evidence_paths"])
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "outputs"
            write_outputs(output, plan)
            self.assertIn("matrix=[]", output.read_text())
            self.assertIn("rust_enabled=false", output.read_text())

    def test_parallel_jobs_and_aggregate_gate(self):
        workflow = yaml.safe_load(Path(".github/workflows/ci.yml").read_text(encoding="utf-8"))
        triggers = workflow.get("on", workflow.get(True))
        self.assertEqual(triggers["pull_request"]["types"], ["opened", "synchronize", "reopened"])
        self.assertEqual(triggers["push"]["branches"], ["dev"])
        jobs = workflow["jobs"]
        self.assertEqual(jobs["verify"]["needs"], "plan")
        self.assertEqual(jobs["qualify"]["needs"], "plan")
        self.assertEqual(set(jobs["result"]["needs"]), {"plan", "verify", "qualify"})
        self.assertEqual(jobs["result"]["name"], "ci")
        self.assertEqual(jobs["result"]["if"], "always()")
        self.assertEqual(jobs["qualify"]["strategy"]["fail-fast"], False)

    def test_cache_paths_and_workspaces_are_action_scoped(self):
        config = read_config(Path("build.yml"))
        base = {"profile":"plan","actions":["validate"],"matrix":[],
                "secondary_profile":"","cache_lane":"plan"}
        plan = runner_plan(Path("."), config, base)
        self.assertEqual(plan["rust_workspaces"], [". -> target"])
        self.assertEqual(plan["cache_paths"], [])
        build = runner_plan(Path("."), config, {**base, "actions":
            ["prepare-forge", "wasmtime-source-input-build"]})
        self.assertEqual(build["cache_paths"], [".cache/python-sources"])
        self.assertIn("experiments/wasm-forge-fixtures -> ../../.cache/wasm-forge-target", build["rust_workspaces"])
        self.assertIn("experiments/wasmtime-probe -> ../../.cache/wasmtime-probe-target", build["rust_workspaces"])
        self.assertNotIn(".cache", build["cache_paths"])
        self.assertIn("wasmtime-resource-build", config["profiles"][config["extended_profile"]]["actions"])
