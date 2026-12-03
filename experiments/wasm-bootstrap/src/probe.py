from forge_bootstrap_math import area

values = {name: index for index, name in enumerate(("a", "b", "c"))}
assert values == {"a": 0, "b": 1, "c": 2}
assert sum(values.values()) == 3
try:
    raise ValueError("fixed exception probe")
except ValueError as error:
    assert str(error) == "fixed exception probe"
result = area(60, 40)
