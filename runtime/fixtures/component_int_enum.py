from enum import IntEnum

from forge import Box, component


class Choice(IntEnum):
    FIRST = 1
    SECOND = 2


choice = Choice.SECOND
CHOICE_MM = Choice.FIRST
assert choice is Choice.SECOND
assert CHOICE_MM is Choice.FIRST


class Base:
    choice = Choice.FIRST


@component
class Child(Base):
    def build(self):
        match self.choice:
            case Choice.FIRST:
                assert self.choice is Choice.FIRST
                return Box(10, 10, 10)
            case Choice.SECOND:
                assert self.choice is Choice.SECOND
                return Box(20, 10, 10)
            case _:
                raise AssertionError("Unexpected enum")


@component
class Parent:
    choice = Choice.FIRST

    def build(self):
        Child(self.choice)
        Child(choice=Choice.FIRST)


model = Parent(choice)
assert Base.choice is Choice.FIRST
assert Child.__wrapped__.choice is Choice.FIRST
assert Parent.__wrapped__.choice is Choice.FIRST
