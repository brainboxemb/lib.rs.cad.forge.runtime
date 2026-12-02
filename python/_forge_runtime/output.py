"""Bounded model output, separate from the machine-readable result."""


class BuildLog:
    """Capture text from stdout and stderr."""

    encoding = "utf-8"

    def __init__(self):
        self.text = ""
        self.truncated = False

    def write(self, text):
        room = 16384 - len(self.text)
        self.text += text[:room]
        self.truncated |= len(text) > room
        return len(text)

    def flush(self):
        pass
