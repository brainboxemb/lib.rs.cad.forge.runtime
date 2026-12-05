"""Reject any change of the consumer's accepted dependency identities."""

import tempfile
import unittest
from pathlib import Path

from buildctl.config import load, select
from buildctl.git_consumer import CONSUMER, measure_artifacts, verify_lock


class GitConsumerTests(unittest.TestCase):
    def setUp(self):
        self.rev = "a" * 40
        self.external = {
            "name": "serde_json",
            "version": "1.0.154",
            "source": "registry+example",
            "checksum": "abc",
        }
        self.members = [
            {"name": name, "version": "0.1.0"}
            for name in ("forge-runtime", "forge-wasmtime-probe")
        ]
        self.workspace = [*self.members, self.external]
        self.consumer = [
            {"name": CONSUMER, "version": "0.0.0"},
            *[
                dict(row, source="git+file:///runtime?rev=" + self.rev + "#" + self.rev)
                for row in self.members
            ],
            dict(self.external),
        ]

    def test_exact_consumer_graph(self):
        self.assertEqual(verify_lock(self.workspace, self.consumer, self.rev), 1)
        for key, value in (
            ("checksum", "other"),
            ("version", "2.0"),
            ("source", "registry+other"),
        ):
            with self.subTest(key=key):
                rows = [*self.consumer[:-1], dict(self.external, **{key: value})]
                with self.assertRaisesRegex(ValueError, "Unaccepted"):
                    verify_lock(self.workspace, rows, self.rev)

    def test_unpinned_or_missing_member(self):
        rows = [
            self.consumer[0],
            dict(self.consumer[1], source="git+file:///runtime#" + "b" * 40),
            *self.consumer[2:],
        ]
        with self.assertRaisesRegex(ValueError, "Unaccepted"):
            verify_lock(self.workspace, rows, self.rev)
        with self.assertRaisesRegex(ValueError, "both exact"):
            verify_lock(self.workspace, self.consumer[:1] + self.consumer[2:], self.rev)

    def test_release_candidate_profile(self):
        plan = select(load(Path("build.yml")), "git-consumer")
        self.assertEqual(
            plan["actions"],
            [
                "validate",
                "prepare-forge",
                "validation-guest-build",
                "execution-guest-build",
                "git-consumer-build",
            ],
        )
        self.assertNotIn(
            "git-consumer-build", select(load(Path("build.yml")), "extended")["actions"]
        )

    def test_artifact_footprint_tracks_actual_unique_files(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            packages = [
                {
                    "id": "consumer",
                    "name": CONSUMER,
                    "version": "0.0.0",
                    "source": None,
                },
                {
                    "id": "runtime",
                    "name": "forge-runtime",
                    "version": "0.1.0",
                    "source": "git+file:///runtime",
                },
                {
                    "id": "host",
                    "name": "forge-wasmtime-probe",
                    "version": "0.1.0",
                    "source": "git+file:///runtime",
                },
                {
                    "id": "external",
                    "name": "wasmtime",
                    "version": "1.0.0",
                    "source": "registry+example",
                },
            ]

            def artifact(package, name, size, kind="lib", fresh=False):
                path = root / name
                path.write_bytes(b"x" * size)
                return {
                    "reason": "compiler-artifact",
                    "package_id": package,
                    "target": {"kind": [kind]},
                    "filenames": [str(path)],
                    "executable": str(path) if kind == "bin" else None,
                    "fresh": fresh,
                }

            exe = artifact("consumer", "consumer.exe", 100, kind="bin")
            runtime = artifact("runtime", "libforge_runtime.rlib", 30, fresh=True)
            host = artifact("host", "libforge_wasmtime_probe.rlib", 50)
            external = artifact("external", "libwasmtime.rlib", 200, fresh=True)
            script = artifact("external", "build-script.exe", 300, kind="custom-build")
            (root / "unrelated.rlib").write_bytes(b"x" * 1000)
            metadata = {"packages": packages}
            messages = [exe, runtime, host, external, external, script]
            path, evidence = measure_artifacts(metadata, messages)
            self.assertEqual(path, Path(exe["executable"]).resolve())
            self.assertEqual(evidence["consumer_executable_bytes"], 100)
            self.assertEqual(evidence["external_library_bytes"], 200)
            self.assertEqual(evidence["external_library_files"], 1)
            self.assertEqual(
                evidence["runtime_member_libraries"]["forge-runtime"]["bytes"], 30
            )
            self.assertEqual(
                evidence["runtime_member_libraries"]["forge-wasmtime-probe"]["bytes"],
                50,
            )
            with self.assertRaisesRegex(ValueError, "one consumer executable"):
                measure_artifacts(metadata, messages[1:])
            with self.assertRaisesRegex(ValueError, "one consumer executable"):
                measure_artifacts(
                    metadata,
                    messages + [artifact("consumer", "other.exe", 10, kind="bin")],
                )
            with self.assertRaisesRegex(ValueError, "Missing runtime member"):
                measure_artifacts(metadata, [exe, runtime, external])
            with self.assertRaisesRegex(ValueError, "different package identities"):
                measure_artifacts(
                    metadata, messages + [dict(external, package_id="host")]
                )
