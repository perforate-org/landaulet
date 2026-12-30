# Go driver for landaulet

The `go/` module provides a zero-dependency Go driver speaking the landaulet protocol (`describe`, `run`, `count`, and `batch`), pinning `GOMAXPROCS(1)` and disabling GC during measured loops for deterministic counts.

## Building and measuring

```sh
(cd go && go build -o /tmp/go-std ./examples/std)
landaulet measure -- /tmp/go-std
```

## Recording Go standard library costs

```sh
(cd go && go build -o /tmp/go-std ./examples/std)
landaulet measure --record crates/cli/costs/go.json -- /tmp/go-std
```

## Finding what is solved again

A recursion can say which state of its problem it is in, first thing in each call. `landaulet measure --backend driver` then tells whether it solves the same subproblems again ([README](../README.md#solving-the-same-again)):

```go
func paths(i, j int) uint64 {
	landaulet.State([2]int{i, j})
	// ...
}
```

## Finding what is searched in vain

A search can say where a node begins and ends, and where it found something. `landaulet measure --backend driver` then tells how much of it led to nothing ([README](../README.md#searching-in-vain)):

```go
func search(b *board) {
	defer landaulet.Node()()
	if b.isSolved() {
		landaulet.Useful()
	}
	// ...
}
```

## Running driver tests

```sh
(cd go && go test ./...)
```
