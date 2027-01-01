"""A whole program: its functions, what its types are made of, and which function a call is of."""

from __future__ import annotations

import functools
import re
from dataclasses import dataclass, field
from typing import Any

from calls import Call, read_call
from function import Function
from generics import Recipe, Stands, held, instance
from kinds import Type, item_of, split
from structure import Structure, behind
from values import Unsupported


@dataclass(eq=False, kw_only=True)
class Program(Structure):
    functions: dict[str, Function]
    # What is written for constants.
    constants: dict[str, str] = field(default_factory=dict)
    # The types of those that are given in another way.
    others: dict[str, Type] = field(default_factory=dict)
    proved: dict[str, Any] = field(default_factory=dict)
    # How instances of functions were made.
    recipes: dict[str, Recipe] = field(default_factory=dict)

    def __post_init__(self) -> None:
        super().__post_init__()
        self._closures = {
            it.types["_1"].behind.name: name
            for name, it in self.functions.items()
            if "{closure#" in name.rsplit("::", 1)[-1] and it.args
        }
        self._methods: dict[str, list[str]] = {}
        for name in self.functions:
            self._methods.setdefault(name.rsplit("::", 1)[-1], []).append(name)

    def constant(self, name: str) -> str | Type | None:
        """What is written for a constant, or its type, if only one can be meant."""
        for known in (self.constants, self.others):
            last = name.rsplit("::", 1)[-1]
            found = [it for it in known if it.rsplit("::", 1)[-1] == last]
            if len(found) > 1:
                found = [it for it in found if f"::{name}".endswith(f"::{it}")]
            if len(found) == 1:
                return known[found[0]]
        return None

    def call(self, text: str) -> Call:
        return read_call(text, self.type)

    def function_of(self, type_: Type) -> Function | None:
        """What a value of this type does when it is called."""
        if type_.is_closure:
            function = self.functions.get(self._closures.get(type_.name))
            stands = held(type_)
            return self.instance(function, stands) if function and stands else function
        item = item_of(type_)
        return self.own(self.call(item.path), None) if item else None

    def instance(self, function: Function, stands: Stands) -> Function:
        """The function with these in place of its parameters."""
        recipe = Recipe(function.name, tuple(sorted(stands.items())))
        name = str(recipe)
        if name not in self.functions:
            self.functions[name] = instance(function, recipe)
            self.recipes[name] = recipe
        return self.functions[name]

    @functools.cache  # noqa: B019
    def wanders(self, pointer: Type) -> bool:
        """Whether a function can get at a pointer of this type in another way than as an argument."""
        types = [it.returns for it in self.functions.values()]
        # What a closure holds is seen by itself alone, and its type says what that is.
        types += [it for of in self.seen if not of.is_closure for it in self.fields(of).values()]
        types += [it for it in self.others.values() if isinstance(it, Type)]
        return any(pointer in it.within() for it in types)

    def own(self, call: Call, given: list[Type] | None) -> Function | None:
        """The function of this program that is called, if it is one of it."""
        if call.path in self.functions:
            return self.functions[call.path]
        named = self._methods.get(call.name, [])
        found = [it for it in named if self._is_of(it, call, given)]
        if not found and call.of and call.trait and self.is_own(call.of):
            # What a macro writes has no `impl` in the source, but says what it is about.
            hidden = [it for it in named if "<impl at" in it and not self.sources.impl(it)]
            found = [it for it in hidden if self._is_about(self.functions[it], call)]
        if len(found) > 1:
            raise Unsupported(f"more than one function that `{call}` may be")
        return self.functions[found[0]] if found else None

    def _is_about(self, function: Function, call: Call) -> bool:
        given = [it.behind for it in [*function.given[:1], function.returns]]
        return call.of in given[1:] if call.trait == "From" else call.of in given[:1]

    def _is_of(self, name: str, call: Call, given: list[Type] | None) -> bool:
        *_, last = split(name, "::")[:-1] or [""]
        # Else it is a default method of a trait, or a function in another module.
        impl = self.sources.impl(name) if last.startswith("<impl at") else None
        if impl is None or call.of is None:
            return False
        of = self.type(impl.of)
        is_same = behind(of).name == behind(call.of).name and (of.name == "&") == (
            call.of.name == "&"
        )
        trait = re.sub(r"<.*", "", impl.trait or "").split("::")[-1] or None
        if not is_same or trait != call.trait:
            return False
        return given is None or "<" not in (impl.trait or "") or self._is_given(name, given)

    def _is_given(self, name: str, given: list[Type]) -> bool:
        """Whether it takes these types. One trait may be written for a type more than once."""
        own = [behind(it).name for it in self.functions[name].given]
        return own == [behind(it).name for it in given]
