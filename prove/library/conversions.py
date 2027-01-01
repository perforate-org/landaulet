"""From one type to another, and copies."""

from __future__ import annotations

from typing import Any

from arithmetic import is_number
from calls import Call
from kinds import Type
from library.asked import NONE, Asked, known
from library.closures import invoke
from library.costs import Deed, cost, longest
from library.maps import MAPS, SETS
from library.taking import gathered
from library.turns import iter_of
from structure import BITS, TEXTS, behind, is_sized
from values import Coll, Made, Number, Ref, Unsupported
from world import span

LENDS = ("deref", "deref_mut", "as_ref", "as_mut", "borrow", "borrow_mut", "as_slice", "as_str")
LENDS += (
    "as_mut_slice",
    "as_bytes",
    "into_boxed_slice",
    "into_boxed_str",
    "as_mut_str",
    "into_vec",
)


@known(
    *(f"Deref::{it}" for it in LENDS),
    *(
        f"{trait}::{it}"
        for trait in ("DerefMut", "AsRef", "AsMut", "Borrow", "BorrowMut")
        for it in LENDS
    ),
    *(f"{of}::{it}" for of in ("Vec", "String", "str", "[]", "Box") for it in LENDS),
    *(
        "AsDisplay::as_display",
        "AsDynError::as_dyn_error",
        "Box::new",
        "Rc::new",
        "Arc::new",
        "String::into_bytes",
        "Cow::into_owned",
    ),
)
def _lent(asked: Asked) -> Any:
    """What stands for the same things as before."""
    return asked.args[0]


@known("Clone::clone", "ToOwned::to_owned", "slice::to_vec", "[]::to_vec", "Option::cloned")
def _copied(asked: Asked) -> Any:
    value = asked.held()
    asked.way.spend(cost(asked.way, Deed.CLONE, _own(asked), asked.sizes()))
    if isinstance(value, Coll) and value.items is not None:
        return Coll(value.len, value.each, value.items[value.start : value.start + value.len])
    return value


def _own(asked: Asked) -> Type:
    """The type of the copy: a slice is copied as a vector is."""
    type_ = asked.type()
    return Type("Vec", type_.args[:1]) if type_.name == "[]" else type_


@known("Option::copied", "Result::copied")
def _plain(asked: Asked) -> Any:
    return asked.held()


@known("From::from", "Into::into")
def _from(asked: Asked) -> Any:
    source, to = asked.type(), behind(asked.to)
    taken = _taken_over(asked, source, to)
    if taken is not None:
        asked.way.spend(taken)
        return asked.args[0]
    if source.name in (*BITS, "char", "f32", "bool") and to.name in (*BITS, "char", "f64"):
        return asked.any()
    if to.name in (*MAPS, *SETS):
        return gathered(asked, iter_of(asked), to)
    if to.name == "Option" and to.args[0] == asked.types[0]:
        return asked.some(asked.args[0])
    function = asked.memory.program.own(Call("from", to, "From"), asked.types)
    if asked.call.name == "into" and function:
        return asked.way.enter(function, asked.args, [*asked.types, asked.to])
    raise Unsupported(f"a `{to}` from a `{source}`")


def _taken_over(asked: Asked, source: Type, to: Type) -> Number | None:
    """What it takes to make the same of another type, or ``None`` if it is not the same."""
    if source == to or is_number(asked.args[0]) and to.name in BITS:
        return 0
    if source.name in TEXTS and to.name in ("String", "dyn", "Vec"):
        return asked.coll().len if source.name == "str" else 0
    if source.name in ("[]", "Vec") and to.name in ("Vec", "[]"):
        return cost(asked.way, Deed.CLONE, _own(asked), asked.sizes())
    return None


@known("TryFrom::try_from", "TryInto::try_into")
def _tried(asked: Asked) -> Any:
    value, of = asked.args[0], behind(asked.to).args[0]
    if of.name not in BITS or not is_number(value):
        raise Unsupported(f"a call of `{asked.call}`")
    least, most = span(of.name)
    if asked.choose(value >= least) and asked.choose(value <= most):
        return Made("", {("Ok", 0): value}, "Ok")
    return Made(variant="Err")


@known("ToString::to_string")
def _shown(asked: Asked) -> Any:
    asked.way.spend(cost(asked.way, Deed.SHOW, asked.type(), asked.sizes()))
    length = longest(asked.type(), asked.sizes())
    if asked.type().name in TEXTS:
        return Coll(length)
    return asked.any() if length is None else Coll(asked.up_to(length))


@known("Default::default")
def _default(asked: Asked) -> Any:
    to = behind(asked.to)
    if is_sized(to):
        return asked.memory.empty(to)
    if to.name == "Option":
        return NONE
    if to.name == "()":
        return ()
    if to.name in BITS:
        return 0
    return False if to.name == "bool" else asked.any()


@known("mem::take", "Option::take", "mem::replace", "Option::replace")
def _taken(asked: Asked) -> Any:
    old = asked.held()
    if asked.call.name == "replace":
        asked.put(asked.some(asked.args[1]) if asked.call.of else asked.args[1])
        return old
    type_ = asked.type()
    if is_sized(type_):
        asked.put(asked.memory.empty(type_))
    elif type_.name == "Option":
        asked.put(NONE)
    else:
        raise Unsupported(f"what is left of a `{type_}`")
    return old


@known("mem::swap")
def _swapped(asked: Asked) -> Any:
    first, second = asked.held(0), asked.held(1)
    asked.put(second, 0)
    asked.put(first, 1)
    return ()


@known("mem::drop")
def _dropped(asked: Asked) -> Any:
    type_, value = asked.types[0], asked.args[0]
    asked.way.spend(cost(asked.way, Deed.DROP, type_, asked.memory.sizes(type_, value)))
    return ()


@known("Fn::call", "FnMut::call_mut", "FnOnce::call_once")
def _called(asked: Asked) -> Any:
    """A closure that is called by name. What it is given comes as a tuple."""
    given, types = asked.args[1], asked.types[1].args
    values = [given.own[("", at)] for at in range(len(types))] if isinstance(given, Made) else []
    return invoke(asked, 0, list(zip(values, types, strict=True)), asked.to)


@known("boxed::box_assume_init_into_vec_unsafe")
def _listed(asked: Asked) -> Any:
    """The end of what ``vec![a, b]`` becomes: the array that was written to what was made for it."""
    made = asked.held()
    while isinstance(made, Made) and len(made.own) == 1:
        made = next(iter(made.own.values()))
    if not isinstance(made, Coll):
        raise Unsupported("a vector of what was not written")
    return made


@known("Box::new_uninit")
def _empty(asked: Asked) -> Any:
    memory = asked.memory
    cell = f"*{memory.world.fresh()}"
    inner = behind(asked.to)
    memory.types[cell], memory.values[cell] = inner, Made()
    return Ref(cell)
