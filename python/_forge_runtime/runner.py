"""Use Forge's existing source-first API and embedded connector."""
import json
import sys

from .output import BuildLog


def run(source, filename, execute_model):
    log = BuildLog()
    previous = sys.stdout, sys.stderr
    sys.stdout = sys.stderr = log
    try:
        payload = _model(source, filename, execute_model)
    except Exception as error:
        payload = {"ok": False, "diagnostic": {"message": str(error), "type": type(error).__name__}}
    finally:
        sys.stdout, sys.stderr = previous
    payload["log"] = {"text": log.text, "truncated": log.truncated}
    return json.dumps(payload)


def _model(source, filename, execute_model):
    from forge import ForgeError
    from forge.forge import Forge

    forge = Forge()
    try:
        model = forge.load_model(source, filename=filename)
        if not execute_model:
            return {"ok": True, "ir": model.to_dict()}
        from forge.backend.solidcraft import EmbeddedConnector, SolidCraftBackend
        from _forge_host import call
        backend = SolidCraftBackend(connector=EmbeddedConnector(call))
        forge.configure_backend(backend)
        with forge:
            built = forge.execute(model)
            bodies = forge.measure()
        return {"ok": True, "bodies": list(built.created_bodies),
                "volumes_mm3": [body.volume_mm3 for body in bodies],
                "native_calls": len(backend.last_commands)}
    except ForgeError as error:
        return {"ok": False, "diagnostic": error.to_dict()}
