"""Repository tooling namespace shared by the independently owned modules."""

from pkgutil import extend_path

__path__ = extend_path(__path__, __name__)
