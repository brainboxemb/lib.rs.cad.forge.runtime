"""Single-source parity of S85 ordinary numeric role inference, not host imports."""
from forge import Box, component, cadmath


def dimensions(length_mm, key_height_mm):
    count = cadmath.floor(length_mm / 100)
    taper_ratio = cadmath.min(key_height_mm, 10) / 10
    width = 10 - 2 * taper_ratio
    height = cadmath.round(length_mm / 2 / 2.5) * 2.5 / 10
    return count, width, height


@component
class Selected:
    length_mm = 250
    key_height_mm = 5

    def build(self):
        count, width, height = dimensions(self.length_mm, self.key_height_mm)
        return Box(count * 10, width, height)


model = Selected()
