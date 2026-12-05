"""Fixed resource probes. Never execute these sources in CPython or Node."""

FUEL = 10_000_000_000
MEMORY = 256 * 1024 * 1024
NAMES = ("python_fuel", "python_epoch", "python_memory", "python_recursion")
LOOP = "while True:\n    pass\n"
ALLOCATION = "blocks = []\nwhile True:\n    blocks.append(bytearray(8 * 1024 * 1024))\n"
RECURSION = """def recurse():
    return recurse()
try:
    recurse()
except RecursionError:
    result = {"recursion": "denied"}
else:
    result = {"recursion": "allowed"}
"""


def fixtures() -> list[dict]:
    """Return the fixed resource exhaustion and recovery fixtures."""
    return [
        {"name": name, "kind": "resource", "source": source}
        for name, source in zip(NAMES, (LOOP, LOOP, ALLOCATION, RECURSION), strict=True)
    ]


def matches(rows: object, enabled: bool) -> bool:
    """Check the resource outcomes expected for the selected qualification mode."""
    if not enabled:
        return rows == []
    if not isinstance(rows, list) or len(rows) != 4:
        return False
    expected = [
        ({"OutOfFuel"}, FUEL, MEMORY, 15_000),
        ({"Interrupt"}, 2**64 - 1, MEMORY, 3_000),
        ({"MemoryLimit"}, FUEL, 96 * 1024 * 1024, 15_000),
        ({"RecursionError", "StackOverflow"}, FUEL, MEMORY, 15_000),
    ]
    for row, name, (outcomes, fuel, memory, timeout) in zip(
        rows, NAMES, expected, strict=True
    ):
        if (
            not isinstance(row, dict)
            or row.get("name") != name
            or row.get("outcome") not in outcomes
        ):
            return False
        if row.get("prelude") is not True or row.get("recovery") is not True:
            return False
        if (row.get("fuel_limit"), row.get("memory_limit"), row.get("timeout_ms")) != (
            fuel,
            memory,
            timeout,
        ):
            return False
        keys = ("fuel_used", "initial_memory_bytes", "memory_bytes", "milliseconds")
        if any(type(row.get(key)) is not int for key in keys):
            return False
        if not (
            0 < row["fuel_used"] <= fuel
            and 0 < row["initial_memory_bytes"] <= row["memory_bytes"] <= memory
            and 0 <= row["milliseconds"] <= timeout + 2000
        ):
            return False
        if name == "python_memory":
            growth = row.get("denied_growth_bytes")
            if (
                row["memory_bytes"] <= row["initial_memory_bytes"]
                or type(growth) is not int
                or growth <= memory
            ):
                return False
        elif row.get("denied_growth_bytes") is not None:
            return False
    return True
