"""Thin adapters for reusing existing ``pytest`` and ``pytest-benchmark`` input generators.

No dependency on ``pytest`` is required: pass the same ``argnames`` / ``argvalues`` used in
``@pytest.mark.parametrize`` or a ``pytest-benchmark`` ``pedantic`` setup callback to obtain a
:class:`landaulet.Bench` ready for :class:`landaulet.Suite`.
"""

from __future__ import annotations

from collections.abc import Callable, Iterable, Sequence
from typing import Any

from landaulet import Bench, Declared, Inputs, Sizes

__all__ = ["from_parametrize", "from_pedantic", "parametrize_points"]


def _parse_argnames(argnames: str | Sequence[str]) -> list[str]:
    if isinstance(argnames, str):
        names = [part.strip() for part in argnames.split(",") if part.strip()]
    else:
        names = [str(name).strip() for name in argnames if str(name).strip()]
    if not names:
        raise ValueError("argnames must name at least one size")
    return names


def parametrize_points(
    argnames: str | Sequence[str], argvalues: Iterable[Any]
) -> list[Sizes]:
    """Converts ``@pytest.mark.parametrize`` ``argnames`` and ``argvalues`` into ``landaulet`` points."""
    names = _parse_argnames(argnames)
    if len(names) == 1:
        only = names[0]
        return [{only: float(value)} for value in argvalues]
    points: list[Sizes] = []
    for row in argvalues:
        values = tuple(row)
        if len(values) != len(names):
            raise ValueError(f"expected {len(names)} values for {names!r}, got {len(values)}")
        points.append({name: float(value) for name, value in zip(names, values, strict=True)})
    return points


def _as_args(value: Any) -> tuple[Any, ...]:
    return value if isinstance(value, tuple) else (value,)


def from_parametrize(
    function: Callable[..., Any],
    argnames: str | Sequence[str],
    argvalues: Iterable[Any],
    build: Callable[..., Any],
    **bench_kwargs: Any,
) -> Bench:
    """Adapts a ``@pytest.mark.parametrize`` parameter table and input builder into a :class:`Bench`.

    ``build`` receives the size arguments by keyword; if it returns a single non-tuple value, it is
    wrapped in a 1-tuple automatically. Extra keyword arguments (such as ``declared``, ``fresh``,
    or ``rounds``) are forwarded to :class:`Bench`.
    """
    points = parametrize_points(argnames, argvalues)
    inputs = Inputs(points, lambda **sizes: _as_args(build(**sizes)))
    return Bench(function, inputs, **bench_kwargs)


def _unpack_pedantic(result: Any) -> tuple[tuple[Any, ...], dict[str, Any]]:
    if (
        isinstance(result, tuple)
        and len(result) == 2
        and isinstance(result[0], tuple)
        and isinstance(result[1], dict)
    ):
        return result[0], result[1]
    return _as_args(result), {}


def from_pedantic(
    function: Callable[..., Any],
    points: list[Sizes],
    setup: Callable[..., Any],
    **bench_kwargs: Any,
) -> Bench:
    """Adapts a ``pytest-benchmark`` ``benchmark.pedantic(target, setup=...)`` callback.

    ``setup(**sizes)`` is called before every round inside ``fresh`` (so setup cost cancels out)
    and may return ``(args, kwargs)`` or a plain argument / tuple of arguments.
    """
    declared = bench_kwargs.pop("declared", None) or getattr(function, "__cost__", None)
    if declared is None:
        raise ValueError(f"{function!r} declares no cost")
    if not isinstance(declared, Declared):
        raise TypeError("declared must be a Declared instance")

    def invoke(state: list[Any], _sizes: Sizes) -> Any:
        args, kwargs = state[0]
        return function(*args, **kwargs)

    def refresh(state: list[Any], sizes: Sizes) -> None:
        state[0] = _unpack_pedantic(setup(**sizes))

    inputs = Inputs(points, lambda **sizes: ([None], sizes))
    return Bench(
        invoke,
        inputs,
        declared=declared,
        fresh=refresh,
        **bench_kwargs,
    )
