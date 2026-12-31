#!/usr/bin/env bash
# Measures what landaulet itself costs, and fails too when a declaration of its own holds only
# because of what nobody declared ("Leaning on what nobody promised" in the README):
#
#     crates/rust/own.sh path/to/landaulet [OPTION OF MEASURE ...]

set -euo pipefail

landaulet="$(realpath "${1:?the landaulet command to measure with}")"
shift
cd "$(dirname "$0")/../.."
report="$(mktemp)"
trap 'rm "$report"' EXIT

# Told what to build, `measure` builds with the debug information that watching takes.
status=0
"$landaulet" measure --format json --package landaulet --example own "$@" >"$report" || status=$?
echo "::group::the whole report"
jq . "$report"
echo "::endgroup::"
jq --raw-output '.functions[] | "\(.name): \(.outcome)"' "$report"
[ "$status" = 0 ] || exit "$status"

# In CI, a line that starts with `::error` or `::warning` is shown on the pull request.
jq --raw-output '.functions[] | .name as $name | .leans // [] | .[]
    | (if .verdict == "unclear" then "warning" else "error" end) as $level
    | "::\($level)::\($name) leans \(.found): \(.advice)"' "$report"
jq --exit-status 'all(.functions[].leans // [] | .[]; .verdict == "unclear")' "$report" >/dev/null

# Without what is seen from outside, nothing would be found to lean on anything.
if ! jq --exit-status 'any(.functions[]; .within // [] | length > 0)' "$report" >/dev/null; then
    echo "own.sh: the functions were not watched, so what they lean on is not known" >&2
    exit 1
fi
