"""Internal diagnostic evidence; no monkey patches and no guessed line numbers."""
import ast
import encodings
import json

filename = "document://test/model.py"
evidence = {}
try:
    ast.parse("from forge import Box\nmodel = Box(\n", filename=filename)
except SyntaxError as error:
    evidence["ast_syntax"] = {
        "filename": error.filename,
        "line": error.lineno,
        "offset": error.offset,
        "message": str(error),
    }

source = "from forge import Box\nmodel = Box(0,2,3)\n"
from forge.model_preprocessor import preprocess_model
from forge.model_parser import root_component_call, root_function_call
tree = ast.parse(source, filename=filename)
transformed = preprocess_model(tree, root_function_call(tree, filename), root_component_call(tree, filename))
evidence["preprocessed"] = ast.dump(transformed, include_attributes=True)

try:
    from forge.forge import Forge
    Forge().load_model(source, filename=filename)
except Exception as error:
    frames = []
    trace = error.__traceback__
    while trace is not None:
        frames.append([trace.tb_frame.f_code.co_filename, trace.tb_lineno])
        trace = trace.tb_next
    evidence["dimension_frames"] = frames

result = json.dumps(evidence)
