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

## Running driver tests

```sh
gcc -std=c11 -O2 -Wall -Wextra -Werror -Ic c/tests/test_driver.c -o /tmp/c-test -lm
/tmp/c-test
```
