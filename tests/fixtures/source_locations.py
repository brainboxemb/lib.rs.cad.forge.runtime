"""Standalone interpreter regression; no Forge, host or compiler monkey-patches."""
import ast
import json

FILENAME = "document://test/model.py"


def syntax_location(source):
    try:
        ast.parse(source, filename=FILENAME)
    except SyntaxError as error:
        return [error.filename, error.lineno]
    raise AssertionError("Invalid source parsed")


def runtime_location(source, transform):
    tree = ast.parse(source, filename=FILENAME)
    if transform:
        # Match Forge's generated wrapper while preserving explicit AST positions.
        class Wrap(ast.NodeTransformer):
            def visit_Call(self, node):
                self.generic_visit(node)
                if isinstance(node.func, ast.Name) and node.func.id == "fail":
                    return ast.copy_location(
                        ast.Call(func=ast.Name(id="identity", ctx=ast.Load()),
                                 args=[node], keywords=[]), node)
                return node
        tree = ast.fix_missing_locations(Wrap().visit(tree))
    def fail():
        raise ValueError("model error")
    try:
        exec(compile(tree, FILENAME, "exec"), {"fail": fail, "identity": lambda x: x})
    except ValueError as error:
        frames = []
        trace = error.__traceback__
        while trace is not None:
            if trace.tb_frame.f_code.co_filename == FILENAME:
                frames.append(trace.tb_lineno)
            trace = trace.tb_next
        return frames
    raise AssertionError("Expected runtime failure")


result = {
    "syntax_unclosed": syntax_location("pass\nmodel = Box(\n"),
    "syntax_invalid": syntax_location("pass\npass\nx = *\n"),
    "plain_ast": runtime_location("pass\nfail()\n", False),
    "generated_ast": runtime_location("pass\nfail()\n", True),
    "nested_ast": runtime_location("def build():\n    x = 'café'\n    fail()\nbuild()\n", True),
}
if __name__ == "__main__":
    print(json.dumps(result, sort_keys=True))
