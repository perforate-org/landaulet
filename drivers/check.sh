#!/usr/bin/env bash
# Tests the drivers in C, C++, Go and WebAssembly, and that they speak the protocol:
#
#     drivers/check.sh path/to/landaulet

set -euo pipefail

landaulet="$(realpath "${1:?the landaulet command to check them with}")"
cd "$(dirname "$0")/.."
built="$(mktemp --directory)"
trap 'rm -r "$built"' EXIT

strict=(-Wall -Wextra -Werror)
# One compiler looks for mistakes with memory, the other tests what is optimized. The sanitizers of
# clang are a package of their own.
declare -A how=([gcc]="-g -fsanitize=address,undefined" [clang]=-O2)
how[g++]="${how[gcc]}"
how[clang++]="${how[clang]}"

for compiler in gcc clang; do
  read -ra flags <<<"${how[$compiler]}"
  c=("$compiler" -std=c11 "${strict[@]}" -Ic c/tests/test_driver.c)
  "${c[@]}" "${flags[@]}" -o "$built/c-test" -lm
  "$built/c-test"
  "${c[@]}" -DLANDAULET_GHOST -fsyntax-only
done

for compiler in g++ clang++; do
  read -ra flags <<<"${how[$compiler]}"
  cpp=("$compiler" -std=c++17 "${strict[@]}" -Icpp cpp/tests/test_driver.cpp)
  "${cpp[@]}" "${flags[@]}" -o "$built/cpp-test"
  "$built/cpp-test"
  "${cpp[@]}" -DLANDAULET_GHOST -fsyntax-only
done

(
  cd go
  unformatted="$(gofmt -l .)"
  if [[ -n "$unformatted" ]]; then
    echo "not as gofmt writes it: $unformatted" >&2
    exit 1
  fi
  go vet ./...
  go vet -tags landaulet_ghost .
  go test ./...
  go build -o "$built/go-std" ./examples/std
)

node --test wasm/tests/test_wasm.mjs

gcc -std=c11 -O2 -Ic c/examples/std.c -o "$built/c-std" -lm
g++ -std=c++17 -O2 -Icpp cpp/examples/std.cpp -o "$built/cpp-std"
"$landaulet" check-driver -- "$built/c-std"
"$landaulet" check-driver -- "$built/cpp-std"
"$landaulet" check-driver -- "$built/go-std"
"$landaulet" check-driver -- node wasm/examples/algo.mjs
