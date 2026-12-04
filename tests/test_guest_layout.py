"""The default guest is the reusable source ABI, not a test fixture."""
from pathlib import Path
import tomllib
import unittest


class GuestLayoutTests(unittest.TestCase):
    def test_default_and_explicit_fixture_modes(self):
        guest = Path("crates/forge-runtime-guest")
        manifest = tomllib.loads((guest / "Cargo.toml").read_text(encoding="utf-8"))
        self.assertEqual(manifest["features"]["default"], ["source-input"])
        self.assertEqual(manifest["features"]["fixed-fixtures"], [])
        self.assertEqual(manifest["features"]["staged-callback"], [])
        source = (guest / "src/lib.rs").read_text(encoding="utf-8")
        self.assertIn('#[cfg(feature = "fixed-fixtures")]\nmod fixed_fixture;', source)
        self.assertNotIn("include_str!", source)
        self.assertNotIn("forge_fixed_fixture(", source)
        fixed = (guest / "src/fixed_fixture.rs").read_text(encoding="utf-8")
        self.assertIn("tests/qualification/fixtures/sources.json", fixed)
        self.assertTrue((guest / "tests/qualification/fixed_guest.mjs").is_file())
        self.assertFalse((guest / "run.mjs").is_file())
