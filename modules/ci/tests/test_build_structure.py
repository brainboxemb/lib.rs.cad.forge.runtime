"""CI policy and build selection are separate and runner setup follows actions."""

import tempfile
import unittest
from pathlib import Path

import yaml
from buildctl.ci_support import runner_plan, write_outputs
from buildctl.configuration import read_config


class StructureTests(unittest.TestCase):
    def test_build_only_selects_profile(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "ci.yml").write_text(
                "schema: 1\ndefault_profile: fast\nprofiles: {fast: {}, full: {}}\n"
            )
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
            root / name
            for name in (
                "Cargo.lock",
                "Cargo.toml",
                "ci.yml",
                "build.yml",
                "runtime/sources.json",
                "patches/rustpython/portable.json",
                "rust-toolchain.toml",
            )
        ]
        for pattern in ("python/**/*.py", "src/**/*.rs", "modules/*/**/*.py"):
            paths.extend(root.glob(pattern))
        for path in paths:
            with self.subTest(path=path.as_posix()):
                self.assertNotIn(
                    b"\r\n",
                    path.read_bytes(),
                    "Use LF for reproducible checkout and frozen sources",
                )

    def test_runner_plan_selects_only_relevant_resources(self):
        config = read_config(Path("build.yml"))
        base = {
            "profile": "plan",
            "actions": ["validate"],
            "matrix": [],
            "secondary_profile": "",
            "cache_lane": "plan",
        }
        plan = runner_plan(Path("."), config, base)
        self.assertFalse(plan["rust_enabled"])
        self.assertEqual(plan["cache_paths"], [])
        self.assertEqual(plan["shared_input_paths"], [])
        self.assertEqual(plan["shared_input_key"], "")
        self.assertEqual(plan["artifact_paths"], [])
        self.assertIn("build/", plan["evidence_paths"])
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "outputs"
            write_outputs(output, plan)
            self.assertIn("matrix=[]", output.read_text())
            self.assertIn("rust_enabled=false", output.read_text())

    def test_parallel_jobs_and_aggregate_gate(self):
        workflow = yaml.safe_load(
            Path(".github/workflows/ci.yml").read_text(encoding="utf-8")
        )
        triggers = workflow.get("on", workflow.get(True))
        self.assertEqual(
            triggers["pull_request"]["types"], ["opened", "synchronize", "reopened"]
        )
        self.assertEqual(triggers["push"]["branches"], ["dev"])
        jobs = workflow["jobs"]
        plan_steps = jobs["plan"]["steps"]
        self.assertEqual(plan_steps[0]["with"]["fetch-depth"], 2)
        selection = next(step for step in plan_steps if step.get("id") == "plan")
        self.assertIn("BUILD_DIFF_BASE", selection["env"])
        self.assertEqual(jobs["verify"]["needs"], "plan")
        self.assertEqual(jobs["qualify"]["needs"], "plan")
        self.assertEqual(set(jobs["result"]["needs"]), {"plan", "verify", "qualify"})
        self.assertEqual(jobs["result"]["name"], "ci")
        self.assertEqual(jobs["result"]["if"], "always()")
        self.assertEqual(jobs["qualify"]["strategy"]["fail-fast"], False)
        self.assertEqual(
            workflow["concurrency"]["group"],
            "ci-${{ github.event_name == 'pull_request' && github.ref || github.run_id }}",
        )
        self.assertTrue(workflow["concurrency"]["cancel-in-progress"])
        self.assertEqual(
            jobs["verify"]["concurrency"]["group"],
            "ci-verify-${{ github.event_name == 'push' && github.ref || github.run_id }}-${{ needs.plan.outputs.profile == 'plan' && 'narrative' || 'build' }}",
        )
        self.assertEqual(
            jobs["qualify"]["concurrency"]["group"],
            "ci-qualify-${{ github.event_name == 'push' && github.ref || github.run_id }}-${{ matrix.os }}",
        )
        self.assertTrue(jobs["verify"]["concurrency"]["cancel-in-progress"])
        self.assertTrue(jobs["qualify"]["concurrency"]["cancel-in-progress"])

    def test_standard_rust_dependency_cache_only_saves_success(self):
        action = yaml.safe_load(
            Path(".github/actions/build/action.yml").read_text(encoding="utf-8")
        )
        cache = next(
            step
            for step in action["runs"]["steps"]
            if step.get("uses") == "Swatinem/rust-cache@v2"
        )
        for name in ("cache-workspace-crates", "cache-bin", "cache-on-failure"):
            self.assertEqual(cache["with"][name], "false")
        self.assertNotIn("cache-directories", cache["with"])
        self.assertNotIn("prefix-key", cache["with"])

    def test_cache_paths_and_workspaces_are_action_scoped(self):
        config = read_config(Path("build.yml"))
        base = {
            "profile": "plan",
            "actions": ["validate"],
            "matrix": [],
            "secondary_profile": "",
            "cache_lane": "plan",
        }
        plan = runner_plan(Path("."), config, base)
        self.assertEqual(plan["rust_workspaces"], [". -> target"])
        self.assertEqual(plan["cache_paths"], [])
        build = runner_plan(
            Path("."),
            config,
            {**base, "actions": ["prepare-forge", "wasmtime-source-input-build"]},
        )
        self.assertEqual(build["cache_paths"], [])
        self.assertEqual(build["shared_input_paths"], [".cache/python-sources"])
        self.assertEqual(len(build["shared_input_key"]), 64)
        self.assertEqual(build["rust_workspaces"], [". -> target"])
        self.assertNotIn(".cache", build["cache_paths"])
        self.assertIn(
            "wasmtime-resource-build",
            config["profiles"][config["extended_profile"]]["actions"],
        )

    def test_shared_input_cache_exact_identity_independent_of_lane(self):
        config = read_config(Path("build.yml"))
        config["runner"]["shared_input_cache"] = {
            "name": "worker-test-v1",
            "actions": ["prepare-validation-test"],
            "paths": [".cache/test-worker"],
            "identity": ["toolchain.rust"],
        }
        base = {
            "profile": "test",
            "actions": ["prepare-validation-test"],
            "matrix": [],
            "secondary_profile": "",
            "cache_lane": "ui",
        }
        a = runner_plan(Path("."), config, base)
        b = runner_plan(Path("."), config, {**base, "cache_lane": "full"})
        self.assertEqual(a["shared_input_paths"], [".cache/test-worker"])
        self.assertEqual(a["shared_input_key"], b["shared_input_key"])
        self.assertEqual(len(a["shared_input_key"]), 64)
        self.assertNotIn(".cache/test-worker", a["cache_paths"])
        config["toolchain"]["rust"] = "different-version"
        c = runner_plan(Path("."), config, base)
        self.assertNotEqual(a["shared_input_key"], c["shared_input_key"])
        no_action = runner_plan(Path("."), config, {**base, "actions": ["validate"]})
        self.assertEqual(no_action["shared_input_key"], "")
        self.assertEqual(no_action["shared_input_paths"], [])
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "outputs"
            write_outputs(output, a)
            self.assertIn(
                "shared_input_key=" + a["shared_input_key"], output.read_text()
            )
            self.assertIn(
                "shared_input_paths<<END_PATHS\n.cache/test-worker", output.read_text()
            )
        config["runner"]["input_caches"].append(
            {"actions": ["prepare-validation-test"], "paths": [".cache/test-worker"]}
        )
        with self.assertRaisesRegex(ValueError, "overlap"):
            runner_plan(Path("."), config, base)

    def test_source_cache_identity_is_independent_of_profile_and_ci_policy(self):
        import copy

        config = read_config(Path("build.yml"))
        base = {
            "profile": "test",
            "actions": ["prepare-forge"],
            "matrix": [],
            "secondary_profile": "",
            "cache_lane": "native",
        }
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for name in config["runner"]["cache_inputs"]:
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b"original")
            a = runner_plan(root, config, base)
            (root / "ci.yml").write_bytes(b"changed policy")
            b = runner_plan(root, config, {**base, "cache_lane": "wasm"})
            self.assertEqual(a["shared_input_key"], b["shared_input_key"])
            self.assertNotEqual(a["input_key"], b["input_key"])
            (root / "runtime/sources.json").write_bytes(
                b"new immutable source inventory"
            )
            c = runner_plan(root, config, base)
            self.assertNotEqual(a["shared_input_key"], c["shared_input_key"])
            self.assertEqual(c["shared_input_paths"], [".cache/python-sources"])
            changed = copy.deepcopy(config)
            changed["runner"]["shared_input_cache"]["identity_files"] = ["../outside"]
            with self.assertRaisesRegex(ValueError, "identity file"):
                runner_plan(root, changed, base)

    def test_default_branch_warm_cache_matches_extended_build_identity(self):
        """Warm expensive dependencies on main, without altering the required PR gate."""
        workflow = yaml.safe_load(
            Path(".github/workflows/warm-cache.yml").read_text(encoding="utf-8")
        )
        triggers = workflow.get("on", workflow.get(True))
        self.assertEqual(set(triggers), {"push", "workflow_dispatch"})
        self.assertEqual(triggers["push"]["branches"], ["main"])
        self.assertIn("Cargo.lock", triggers["push"]["paths"])
        self.assertIn(".github/workflows/warm-cache.yml", triggers["push"]["paths"])
        self.assertNotIn("docs/**", triggers["push"]["paths"])
        job = workflow["jobs"]["warm"]
        self.assertEqual(job["if"], "github.ref == 'refs/heads/main'")
        self.assertEqual(
            job["strategy"]["matrix"]["os"], ["ubuntu-latest", "windows-latest"]
        )
        self.assertEqual(workflow["permissions"], {"contents": "read"})
        from buildctl.config import load, select

        config = load(Path("build.yml"))
        warm_profile = job["steps"][1]["with"]["profile"]
        warm = runner_plan(Path("."), config, select(config, warm_profile))
        full = runner_plan(
            Path("."), config, select(config, config["extended_profile"])
        )
        for key in (
            "cache_lane",
            "rust",
            "rust_workspaces",
            "shared_input_key",
            "shared_input_paths",
        ):
            self.assertEqual(warm[key], full[key], key)
        self.assertTrue(set(warm["actions"]) < set(full["actions"]))
        self.assertIn("runtime", warm["actions"])
        self.assertIn("validation-worker-build", warm["actions"])
