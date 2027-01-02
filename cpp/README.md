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

## Finding what is searched in vain

A search can say where a node begins and ends, and where it found something. `landaulet measure --backend driver` then tells how much of it led to nothing ([README](../README.md#searching-in-vain)):

```cpp
void search(Board& board) {
    landaulet::Node node; // ends with the call
    if (board.is_solved()) landaulet::useful();
    // ...
}
```

## Finding dearer inputs and secrets given away

On x86-64 Linux, `landaulet measure --search` changes the inputs that the driver readies to find some on which a function costs more than it declares ([README](../README.md#dearer-inputs-than-your-own)), and a cost such as `"n, constant_time: key"` has `landaulet measure` look for two keys that the function treats differently ([README](../README.md#giving-a-secret-away)). Nothing has to be written for either but that.

```sh
g++ -std=c++17 -O2 -g -Icpp cpp/examples/adversaries.cpp -o /tmp/adversaries
landaulet measure --search -- /tmp/adversaries
g++ -std=c++17 -O2 -g -Icpp cpp/examples/secrets.cpp -o /tmp/secrets
landaulet measure -- /tmp/secrets
```

## Running driver tests

```sh
g++ -std=c++17 -O2 -Wall -Wextra -Werror -Icpp cpp/tests/test_driver.cpp -o /tmp/cpp-test
/tmp/cpp-test
```
