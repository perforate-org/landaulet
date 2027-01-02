# C driver for landaulet

`landaulet.h` is a zero-dependency, header-only C11 driver that speaks the landaulet protocol (`describe`, `run`, and `batch`).

## Building and measuring

Compile your driver with optimizations and symbol information (`-std=c11 -O2 -g`), then pass the binary to `landaulet measure`:

```sh
gcc -std=c11 -O2 -g -Ic c/examples/std.c -o /tmp/c-std -lm
landaulet measure -- /tmp/c-std
```

## Recording C standard library costs

```sh
gcc -std=c11 -O2 -g -Ic c/examples/std.c -o /tmp/c-std -lm
landaulet measure --record crates/cli/costs/c.json -- /tmp/c-std
```

## Finding what is solved again

A recursion can say which state of its problem it is in, first thing in each call. `landaulet measure --backend driver` then tells whether it solves the same subproblems again ([README](../README.md#solving-the-same-again)):

```c
static uint64_t paths(int i, int j) {
    LANDAULET_STATE(i, j); /* or landaulet_state(&key, sizeof key) */
    /* ... */
}
```

## Finding what is searched in vain

A search can say where a node begins and ends, and where it found something. `landaulet measure --backend driver` then tells how much of it led to nothing ([README](../README.md#searching-in-vain)):

```c
static void search(board *b) {
    landaulet_node_enter();
    if (is_solved(b)) landaulet_useful();
    /* ... */
    landaulet_node_leave(); /* on every way out */
}
```

## Finding dearer inputs and secrets given away

On x86-64 Linux, `landaulet measure --search` changes the inputs that the driver readies to find some on which a function costs more than it declares ([README](../README.md#dearer-inputs-than-your-own)), and a cost such as `"n, constant_time: key"` has `landaulet measure` look for two keys that the function treats differently ([README](../README.md#giving-a-secret-away)). Nothing has to be written for either but that. What the state is, landaulet finds out by the variables that your functions keep it in ([how](../README.md#pointers-in-c)).

```sh
gcc -std=c11 -O2 -g -Ic c/examples/adversaries.c -o /tmp/adversaries -lm
landaulet measure --search -- /tmp/adversaries
gcc -std=c11 -O2 -g -Ic c/examples/secrets.c -o /tmp/secrets -lm
landaulet measure -- /tmp/secrets
```

## Running driver tests

```sh
gcc -std=c11 -O2 -Wall -Wextra -Werror -Ic c/tests/test_driver.c -o /tmp/c-test -lm
/tmp/c-test
```
