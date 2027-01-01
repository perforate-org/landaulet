"""What MIR leaves out and the source says: how types are declared, and what each ``impl`` is of."""

from __future__ import annotations

import functools
import re
from collections.abc import Iterator
from dataclasses import dataclass, field
from pathlib import Path

from kinds import Field, Type, parted, split

COMMENT = re.compile(
    r'//[^\n]*|/\*.*?\*/|r(#*)".*?"\1|"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\\n])\'', re.DOTALL
)
DECLARED = re.compile(r"\b(struct|enum|union)\s+(\w+)\s*(<[^{(;]*?>)?\s*(where[^{;]*)?(?=[{(;])")
ATTRIBUTES = re.compile(r"#!?\[(?:[^\[\]]|\[[^\[\]]*\])*\]")
SPAN = re.compile(r"<impl at (.+?):(\d+):(\d+): (\d+):(\d+)>")


@dataclass
class Declared:
    """A type as the source declares it. What its fields are of is text still."""

    params: list[str]
    fields: dict[Field, tuple[str, str]] = field(default_factory=dict)
    # Empty for a struct.
    variants: list[str] = field(default_factory=list)


@dataclass(frozen=True)
class Impl:
    """What an ``impl`` is of: a type, and a trait if it is one of a trait."""

    of: str
    trait: str | None


class Sources:
    """The files of a crate."""

    def __init__(self, source: Path | None) -> None:
        self._at = source
        self._texts = dict(self._read()) if source else {}

    def _read(self) -> Iterator[tuple[Path, str]]:
        files = [self._at] if self._at.is_file() else sorted((self._at / "src").rglob("*.rs"))
        for file in files:
            if file.suffix == ".rs":
                yield file, file.read_text()

    @functools.cached_property
    def _plain(self) -> dict[Path, str]:
        """The files with blanks for what is no code, so that all else stays where it is."""
        return {at: COMMENT.sub(_blank, text) for at, text in self._texts.items()}

    @functools.cached_property
    def _declared(self) -> dict[str, list[tuple[Path, Declared]]]:
        found: dict[str, list[tuple[Path, Declared]]] = {}
        for at, text in self._plain.items():
            bare = ATTRIBUTES.sub("", text)
            for it in DECLARED.finditer(bare):
                found.setdefault(it[2], []).append((at, _declared(it, bare)))
        return found

    def declared(self, name: str) -> Declared | None:
        """That of the type with this full name, if only one can be meant."""
        *modules, last = name.split("::")
        found = self._declared.get(last, [])
        if len(found) > 1:
            found = [it for it in found if _path(it[0])[-len(modules) :] == modules]
        return found[0][1] if len(found) == 1 else None

    @functools.cache  # noqa: B019
    def impl(self, name: str) -> Impl | None:
        """What the ``impl`` in the name of a function is of."""
        span = SPAN.search(name)
        lines = self._lines(span[1]) if span else None
        if not lines:
            return None
        row, start, end = int(span[2]) - 1, int(span[3]) - 1, int(span[5]) - 1
        first = lines[row][start:]
        if not first.startswith(("impl", "unsafe impl", "default impl")):
            # What `derive` writes is where the name of the trait is.
            after = "\n".join([lines[row][end:], *lines[row + 1 :]])
            of = DECLARED.search(ATTRIBUTES.sub("", after))
            return Impl(of[2], lines[row][start:end]) if of else None
        head = "\n".join([first, *lines[row + 1 : row + 40]])
        return _impl(head[head.index("impl") + 4 :].strip())

    def item(self, name: str) -> str | None:
        """What an iterator gives that a function makes something of."""
        impl = self.impl(name) if name.endswith("::from_iter") else None
        found = re.fullmatch(r"FromIterator<(.*)>", impl.trait or "", re.DOTALL) if impl else None
        return found[1] if found else None

    @functools.cache  # noqa: B019
    def _lines(self, file: str) -> list[str] | None:
        ends = Path(file).parts
        for at, text in self._plain.items():
            own = at.absolute().parts
            if own[-len(ends) :] == ends or len(self._plain) == 1:
                return text.split("\n")
        return None


def _blank(found: re.Match[str]) -> str:
    return re.sub(r"[^\n]", " ", found[0])


def _path(file: Path) -> list[str]:
    """The modules that a file is."""
    parts = file.with_suffix("").parts
    within = parts[len(parts) - parts[::-1].index("src") :] if "src" in parts else ()
    return [it for it in within if it not in ("lib", "main")]


def _impl(head: str) -> Impl:
    if head.startswith("<"):
        head = parted(head)[1]
    head = re.split(r"\{|\bwhere\b", head)[0].strip()
    trait, of, type_ = head.partition(" for ")
    return Impl(type_.strip(), trait.strip()) if of else Impl(head, None)


def _declared(found: re.Match[str], text: str) -> Declared:
    params = [re.split(r"[:=]", it)[0].strip() for it in split((found[3] or "<>")[1:-1])]
    declared = Declared([it for it in params if not it.startswith(("'", "const "))])
    body = text[found.end() :]
    if found[1] == "enum":
        for variant in split(parted(body)[0]):
            name = re.match(r"\w+", variant)[0]
            declared.variants.append(name)
            declared.fields |= _fields(name, variant[len(name) :].strip())
    elif found[1] == "struct":
        declared.fields = _fields("", body)
    return declared


def _fields(variant: str, body: str) -> dict[Field, tuple[str, str]]:
    """The name and the type of each. One without a name has its place for it."""
    if not body.startswith(("(", "{")):
        return {}
    fields = {}
    for at, it in enumerate(split(parted(body)[0])):
        plain = re.sub(r"^pub\b(?:\s*\([^)]*\))?", "", it).strip()
        name, _, type_ = plain.partition(":") if body[0] == "{" else (str(at), "", plain)
        fields[variant, at] = (name.strip(), type_.strip())
    return fields


def resolved(declared: Declared, of: Type, read: object) -> dict[Field, Type]:
    """The types of its fields, with what the type is of in place of its parameters."""
    given = dict(zip(declared.params, of.args))
    return {at: _put(read(type_), given) for at, (_, type_) in declared.fields.items()}


def _put(type_: Type, given: dict[str, Type]) -> Type:
    if type_.name in given and not type_.args:
        return given[type_.name]
    return Type(type_.name, tuple(_put(it, given) for it in type_.args))
