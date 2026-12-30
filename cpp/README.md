# C++ driver for landaulet

`landaulet.hpp` is a zero-dependency, header-only C++17 driver that speaks the landaulet protocol (`describe`, `run`, and `batch`).

## Building and measuring

Compile your driver with optimizations and symbol information (`-O2 -g`), then pass the binary to `landaulet measure`:

```sh
g++ -std=c++17 -O2 -g -Icpp cpp/examples/std.cpp -o /tmp/cpp-std
landaulet measure -- /tmp/cpp-std
```

## Recording STL costs

```sh
g++ -std=c++17 -O2 -g -Icpp cpp/examples/std.cpp -o /tmp/cpp-std
landaulet measure --record crates/cli/costs/cpp.json -- /tmp/cpp-std
```

## Finding what is solved again

A recursion can say which state of its problem it is in, first thing in each call. `landaulet measure --backend driver` then tells whether it solves the same subproblems again ([README](../README.md#solving-the-same-again)):

```cpp
std::uint64_t paths(int i, int j) {
    landaulet::state(i, j);
    // ...
}
```

## Running driver tests

```sh
g++ -std=c++17 -O2 -Wall -Wextra -Werror -Icpp cpp/tests/test_driver.cpp -o /tmp/cpp-test
/tmp/cpp-test
```
