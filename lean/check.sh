#!/usr/bin/env bash
# Checks the proofs, and that they rest on nothing but the axioms of Lean itself: a proof that was
# left out would show as one more. Needs the `lean` that `lean-toolchain` names on the PATH.
set -euo pipefail
cd "$(dirname "$0")"

theorems=(is_within_is_right is_within_finds_all reduced_is_the_order cost_within_order
  order_within_cost cost_add cost_mul sqrt_term log2_term power_of_cost)

lake build --wfail Landaulet

asked="$(mktemp --suffix .lean)"
trap 'rm -f "$asked"' EXIT
{
  echo "import Landaulet"
  printf '#print axioms Landaulet.%s\n' "${theorems[@]}"
} > "$asked"
axioms="$(lake env lean "$asked")"
echo "$axioms"
own="depends on axioms: \[propext, Classical\.choice, Quot\.sound\]$"
[ "$(grep --count "$own" <<< "$axioms")" -eq "${#theorems[@]}" ]
