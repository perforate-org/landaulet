"""The names of types as MIR writes them, and the types that they stand for."""

from __future__ import annotations

import functools
import re

from kinds import ANY_ITERATOR, Type, split

# Names that more than one module of the standard library has, and so are kept with their module.
SHARED = {"Iter", "IterMut", "IntoIter", "Keys", "Values", "ValuesMut", "IntoKeys", "IntoValues"}


SHARED |= {"Entry", "Drain", "Range", "Once", "Empty", "Error"}


class Names:
    """The full names of types whose short ones are written where that is clear."""

    def __init__(self, text: str) -> None:
        full: dict[str, set[str]] = {}
        for name in set(re.findall(r"(?<![\w:@/])[a-z_]\w*(?:::\w+)*::[A-Z]\w*", text)):
            last = name.rsplit("::", 1)[1]
            if not name.startswith(("std::", "core::", "alloc::")):
                full.setdefault(last, set()).add(name)
        self._full = full

    def of(self, name: str) -> str:
        first, *_, last = name.split("::") if "::" in name else (name, name)
        if first in ("std", "core", "alloc"):
            return "::".join(name.split("::")[-2:]) if last in SHARED else last
        # A short one stands for the longest that ends with it, if there is only one way to go on.
        ends = [it for it in self._full.get(last, ()) if f"::{it}".endswith(f"::{name}")]
        longest = max(ends, key=len, default=name)
        return longest if all(f"::{longest}".endswith(f"::{it}") for it in ends) else name

    @functools.cached_property
    def read(self) -> functools._lru_cache_wrapper[Type]:
        return functools.cache(self._read)

    def _read(self, text: str) -> Type:
        text = re.sub(r"^for<[^>]*> ", "", text.strip())
        if found := re.match(r"(&)(?:'\w+ )?(mut )?(.*)|(\*)(?:const|mut) (.*)", text, re.DOTALL):
            name = "*" if found[4] else "&mut" if found[2] else "&"
            return Type(name, (self.read(found[3] or found[5]),))
        for name, by in (("[]", ";"), ("()", ",")):
            if text.startswith(name[0]):
                return Type(name, tuple(map(self.read, split(text[1:-1], by))))
        if re.match(r"(?:unsafe )?(?:extern .* )?fn\(|dyn |impl |<|\{closure@", text):
            return self._unnamed(text)
        return self._named(text)

    def _unnamed(self, text: str) -> Type:
        """A type that is known by what it does alone."""
        if text.startswith("{closure@"):
            return Type(text)
        if found := re.match(r"impl .*?(?:Iterator|IntoIterator)<(.*)>", text, re.DOTALL):
            items = [it[7:] for it in split(found[1]) if it.startswith("Item = ")]
            return Type(ANY_ITERATOR, (self.read(items[0]),)) if items else Type(f"impl {text}")
        if text.startswith("fn(") and "{" not in text:
            # The same pointer may be written with lifetimes, and with other names for its types.
            text = re.sub(r"'\w+ ", "", text)
            text = re.sub(r"[a-z_]\w*(?:::\w+)+|[A-Z]\w*", lambda it: self.of(it[0]), text)
        return Type(re.split(r"[ (]", text)[0] + " " + text)

    def _named(self, text: str) -> Type:
        found = re.match(r"([\w:!]*?)(?:::)?(<.*)?$", text, re.DOTALL)
        if not found:
            return Type(f"? {text}")
        name, rest = found.groups()
        args = [it for it in split(rest[1:-1]) if not it.startswith("'")] if rest else []
        kept = [it for it in args if not re.match(r"\w+ = |\d", it)]
        return Type(self.of(name), tuple(map(self.read, kept)))
