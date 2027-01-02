#!/usr/bin/env bash
# Fetches the sources that the drivers here measure, from crates.io and PyPI, where they lie inside
# packages for Rust and Python. What is fetched has to be what was measured: `sources.sha256` says.
#
#     real/fetch.sh DIRECTORY
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$1/archives" "$1/src"
cd "$1"

while read -r _ archive; do
    [ -f "archives/$archive" ] && continue
    case $archive in
    *.crate)
        package=${archive%.crate}
        # The version begins at the first dash that a digit follows.
        name=$(sed -E 's/-[0-9]+\..*//' <<<"$package")
        curl -fsSL --retry 4 -o "archives/$archive" \
            "https://static.crates.io/crates/$name/${package//+/%2B}.crate"
        ;;
    *.tar.gz)
        name=$(sed -E 's/-[0-9]+\..*//' <<<"$archive")
        curl -fsSL --retry 4 -o "archives/$archive" \
            "https://files.pythonhosted.org/packages/source/${name:0:1}/$name/$archive"
        ;;
    esac
done <"$here/sources.sha256"

(cd archives && sha256sum --check --quiet "$here/sources.sha256")
for archive in archives/*; do
    tar -xzf "$archive" -C src
done
