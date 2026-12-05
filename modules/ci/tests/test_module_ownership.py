"""Check owned source/test layout and declared Python module dependencies."""

import ast
import importlib.util
import tomllib
import unittest
from pathlib import Path

from buildctl.checks import test_directories

ROOT = Path(__file__).resolve().parents[3]


class ModuleOwnershipTests(unittest.TestCase):
    def test_each_module_has_one_owner_and_discoverable_tests(self):
        modules = sorted(path for path in (ROOT / "modules").iterdir() if path.is_dir())
        directories = test_directories(ROOT)
        self.assertEqual(
            directories, [ROOT / "tests", *(module / "tests" for module in modules)]
        )
        owners = source_owners(modules)
        for name, path in owners.items():
            qualified = "buildctl" if name == "__init__" else f"buildctl.{name}"
            spec = importlib.util.find_spec(qualified)
            self.assertIsNotNone(spec, qualified)
            self.assertEqual(Path(spec.origin).resolve(), path.resolve(), qualified)

    def test_cross_module_imports_require_declared_dependencies(self):
        modules = sorted(path for path in (ROOT / "modules").iterdir() if path.is_dir())
        owners = source_owners(modules)
        for module in modules:
            metadata = tomllib.loads(
                (module / "pyproject.toml").read_text(encoding="utf-8")
            )["project"]
            self.assertEqual(metadata["name"], f"forge-runtime-{module.name}")
            declared = {value.split("==")[0] for value in metadata["dependencies"]}
            for path in (module / "src/buildctl").glob("*.py"):
                for imported in local_imports(path):
                    self.assertIn(imported, owners, f"{path}: {imported}")
                    other = owners[imported].parents[2].name
                    if other != module.name:
                        self.assertIn(f"forge-runtime-{other}", declared, str(path))


    def test_public_definitions_precede_private_helpers(self):
        for path in sorted((ROOT / "modules").glob("*/src/**/*.py")):
            tree = ast.parse(path.read_text(encoding="utf-8"))
            scopes = [("<module>", tree.body)] + [
                (node.name, node.body)
                for node in tree.body
                if isinstance(node, ast.ClassDef)
            ]
            for name, body in scopes:
                private = []
                for node in body:
                    if not isinstance(
                        node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)
                    ):
                        continue
                    if node.name.startswith("_") and not node.name.startswith("__"):
                        private.append(node.name)
                    elif not node.name.startswith("_"):
                        self.assertFalse(
                            private,
                            f"{path.relative_to(ROOT)}:{name}.{node.name} follows {private}",
                        )


def source_owners(modules: list[Path]) -> dict[str, Path]:
    """Map all tooling modules to their unique physical owner."""
    result = {}
    for module in modules:
        for path in sorted((module / "src/buildctl").glob("*.py")):
            if path.stem in result:
                raise ValueError(f"Duplicate tooling module: {path.stem}")
            result[path.stem] = path
    return result


def local_imports(path: Path) -> set[str]:
    """Collect internal import targets, including imports inside functions."""
    result = set()
    for node in ast.walk(ast.parse(path.read_text(encoding="utf-8"))):
        if isinstance(node, ast.ImportFrom):
            if node.level == 1:
                if node.module:
                    result.add(node.module.split(".")[0])
                else:
                    result.update(alias.name for alias in node.names)
            elif node.module and node.module.startswith("buildctl."):
                result.add(node.module.split(".")[1])
        elif isinstance(node, ast.Import):
            result.update(
                alias.name.split(".")[1]
                for alias in node.names
                if alias.name.startswith("buildctl.")
            )
    return result
