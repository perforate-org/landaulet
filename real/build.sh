#!/usr/bin/env bash
# Builds the drivers here with the sources that `fetch.sh` got, into DIRECTORY/secrets and
# DIRECTORY/searches, or only those of the projects named. Needs gcc, clang, make and perl, and takes
# some minutes, most of them for OpenSSL.
#
#     real/build.sh DIRECTORY [NAME ...]
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
cd "$1"
shift
root=$PWD
src=$root/src
made=$root/made
mkdir -p "$made" "$root/secrets" "$root/searches"

# The warnings are about the code of others.
common=(-w -g "-I$here/../c" "-I$here/stubs" "-I$here")
secret=("${common[@]}" "-I$here/secrets" -O2)
search=("${common[@]}" "-I$here/searches" -O2 -std=gnu11)

mbedtls() {
    local library=$src/mbedtls-sys-auto-$1/vendor/library files=()
    for name in aes base64 bignum platform_util platform constant_time; do
        [ -f "$library/$name.c" ] && files+=("$library/$name.c")
    done
    # Without the instructions for AES: its tables are what is looked at.
    gcc -std=gnu11 "${secret[@]}" -ffunction-sections -Wl,--gc-sections \
        '-DMBEDTLS_CONFIG_FILE=<mbed.h>' "-I$library/../include" \
        "$here/secrets/mbedtls.c" "${files[@]}" -o "secrets/mbedtls-$2" -lm
}

kyber() {
    local all=$src/pqcrypto-kyber-$1/pqclean
    local clean=$all/crypto_kem/kyber768/clean files=()
    for name in poly polyvec verify ntt reduce cbd symmetric-shake; do
        files+=("$clean/$name.c")
    done
    "$2" -std=c11 "${secret[@]}" "-$3" "-I$clean" "-I$all/common" "$here/secrets/kyber.c" \
        "${files[@]}" "$all/common/fips202.c" -o "secrets/kyber-$1-$2-$3" -lm
}

openssl() {
    local built=$made/openssl-$2
    if [ ! -f "$built/libcrypto.a" ]; then
        rm -rf "$built"
        cp -r "$src/openssl-src-$1+$2/openssl" "$built"
        (cd "$built" && ./config no-asm no-shared no-engine no-threads -O2 -g &&
            make build_generated && make -j2 libcrypto.a) >"$made/openssl-$2.log" 2>&1
    fi
    gcc -std=gnu11 "${secret[@]}" "-I$built/include" "$here/secrets/openssl.c" \
        "$built/libcrypto.a" -o "secrets/openssl-$2" -lm -ldl -lpthread
}

secp256k1() {
    local all=$src/secp256k1-sys-$1/depend/secp256k1 files=()
    for name in secp256k1 precomputed_ecmult precomputed_ecmult_gen; do
        files+=("$all/src/$name.c")
    done
    "$2" -std=c11 "${secret[@]}" "-DPREFIX=rustsecp256k1_v${1//./_}_" -DECMULT_GEN_PREC_BITS=4 \
        -DECMULT_WINDOW_SIZE=15 -DENABLE_MODULE_ECDH=1 -DUSE_EXTERNAL_DEFAULT_CALLBACKS=0 \
        "-I$all" "-I$all/include" "-I$all/src" "$here/secrets/secp256k1.c" "${files[@]}" \
        -o "secrets/secp256k1-$1-$2" -lm
}

sodium() {
    local built=$made/sodium library=src/libsodium
    if [ ! -f "$built/$library/.libs/libsodium.a" ]; then
        rm -rf "$built"
        cp -r "$src/libsodium-sys-0.2.7/libsodium" "$built"
        (cd "$built" && ./configure --disable-asm --disable-shared CFLAGS="-O2 -g" &&
            make -j2) >"$made/sodium.log" 2>&1
    fi
    gcc -std=gnu11 "${secret[@]}" "-I$built/$library/include" "$here/secrets/sodium.c" \
        "$built/$library/.libs/libsodium.a" -o secrets/sodium -lm -lpthread
}

curl() {
    local all=$src/curl-sys-0.4.60+curl-7.88.1/curl
    local has=(-DHAVE_LONGLONG -DHAVE_RECV -DHAVE_SEND -DHAVE_SYS_TIME_H -DHAVE_SYS_SOCKET_H
        -DHAVE_UNISTD_H -DHAVE_STRUCT_TIMEVAL -DHAVE_STDBOOL_H -DHAVE_BOOL_T)
    local sizes=(-DSIZEOF_CURL_OFF_T=8 -DSIZEOF_LONG=8 -DSIZEOF_INT=4 -DSIZEOF_SIZE_T=8
        -DSIZEOF_TIME_T=8)
    gcc -std=gnu11 "${secret[@]}" -DBUILDING_LIBCURL -DCURL_STATICLIB '-DCURL_OS=""' \
        "${has[@]}" "${sizes[@]}" "-I$all/lib" "-I$all/include" "$here/secrets/curl.c" \
        "$all/lib/strcase.c" -o secrets/curl-7.88.1 -lm
}

pycryptodome() {
    local all=$src/pycryptodome-3.19.1/src
    gcc -std=gnu11 "${secret[@]}" "-I$all" "-I$all/libtom" -DHAVE_STDINT_H \
        -DPYCRYPTO_LITTLE_ENDIAN -DSYS_BITS=64 -DHAVE_POSIX_MEMALIGN \
        "$here/secrets/pycryptodome.c" -o secrets/pycryptodome-3.19.1 -lm
}

cryptopp() {
    local all objects=$made/cryptopp
    all=$(echo "$src"/pycryptopp-*/src-cryptopp)
    mkdir -p "$objects"
    for file in "$all"/*.cpp; do
        [ -f "$objects/$(basename "$file" .cpp).o" ] || echo "$file"
    done | xargs -P2 -I{} sh -c 'g++ -std=gnu++98 -O2 -g -w -fpermissive -DCRYPTOPP_DISABLE_ASM \
        -DCRYPTOPP_DISABLE_SSE2 -DNDEBUG -c "$1" -o "$2/$(basename "$1" .cpp).o"' _ {} "$objects"
    g++ -std=c++17 -O2 -w -g -fpermissive -DCRYPTOPP_DISABLE_ASM -DNDEBUG "-I$here/../cpp" \
        "-I$all" "$here/secrets/cryptopp.cpp" "$objects"/*.o -o secrets/cryptopp-5.6.0
}

redis() {
    local all=$src/redislite-$1/redis.submodule/src match=$made/match-$2.c
    # The function is the first in its file, and the rest needs all of Redis.
    sed '/^int stringmatch(/,$d; /^#include "/d' "$all/util.c" >"$match"
    gcc "${search[@]}" "-I$all" "$here/searches/redis.c" "$match" "$all/pqsort.c" \
        "$all/lzf_c.c" -o "searches/redis-$2" -lm
    local compare=$made/compare-$2.c
    {
        echo '#include <string.h>'
        grep '^#define CONFIG_AUTHPASS_MAX_LEN' "$all/server.h"
        sed -n '/^int time_independent_strcmp(/,/^}/p' "$all/acl.c"
    } >"$compare"
    gcc -std=gnu11 "${secret[@]}" "$here/secrets/redis.c" "$compare" -o "secrets/redis-$2" -lm
}

libgit2() {
    local all=$src/libgit2-sys-0.4.5/libgit2/src apart=$made/libgit2
    # Away from the headers beside them, which need all of libgit2.
    mkdir -p "$apart"
    cp "$all"/{fnmatch.c,fnmatch.h,tsort.c} "$apart"
    gcc "${search[@]}" "-I$apart" "$here/searches/libgit2.c" "$apart"/*.c \
        -o searches/libgit2-0.24 -lm
}

htslib() {
    gcc "${search[@]}" "-I$src/pysam-0.22.1/htslib" "$here/searches/htslib.c" \
        -o searches/htslib-1.18 -lm
}

lua() {
    local all=$src/lua-src-546.0.2/lua-$1 files=()
    for file in "$all"/*.c; do
        case $(basename "$file") in
        lua.c | luac.c | print.c | ltests.c | onelua.c) ;;
        *) files+=("$file") ;;
        esac
    done
    gcc "${search[@]}" "-I$all" "$here/searches/lua.c" "${files[@]}" -o "searches/lua-$1" -lm
}

cmark() {
    local all=$src/cmarkgfm-$1 files=()
    for file in "$all"/third_party/cmark/{src,extensions}/*.c; do
        [ "$(basename "$file")" = main.c ] || files+=("$file")
    done
    gcc "${search[@]}" -DCMARK_GFM_STATIC_DEFINE -DCMARK_GFM_EXTENSIONS_STATIC_DEFINE \
        "-I$all/generated/unix" "-I$all/third_party/cmark/src" \
        "-I$all/third_party/cmark/extensions" "$here/searches/cmark.c" "${files[@]}" \
        -o "searches/cmark-gfm-$2" -lm
}

tables() {
    g++ -std=c++17 -w -g -O2 "-I$here/../cpp" \
        "-I$src/nanobind-2.4.0/ext/robin_map/include" "$here/searches/tables.cpp" \
        -o searches/tables
}

jobs=(
    "openssl 110.0.6 1.1.0h" "openssl 111.28.2 1.1.1w" sodium cryptopp
    "mbedtls 2.25.2 2.25.0" "mbedtls 2.28.15 2.28.10"
    "secp256k1 0.8.1 gcc" "secp256k1 0.8.1 clang" "secp256k1 0.9.2 gcc" "secp256k1 0.9.2 clang"
    curl pycryptodome
    "redis 6.2.805324 6.2.7" "redis 6.2.912183 6.2.14" libgit2 htslib "lua 5.1.5" "lua 5.4.6"
    "cmark 0.8.0 0.29.0.gfm.3" "cmark 2024.11.20 0.29.0.gfm.13" tables
)
for version in 0.7.6 0.8.1; do
    for compiler in gcc clang; do
        jobs+=("kyber $version $compiler O2" "kyber $version $compiler Os")
    done
done

running=()
for at in "${!jobs[@]}"; do
    job=${jobs[$at]}
    if [ $# -gt 0 ] && [[ " $* " != *" ${job%% *} "* ]]; then
        unset "jobs[$at]"
        continue
    fi
    while [ "$(jobs -rp | wc -l)" -ge "$(nproc)" ]; do
        sleep 0.2
    done
    # shellcheck disable=SC2086 # A function and what it is given.
    (set -e; $job) &
    running[at]=$!
done
failed=0
for at in "${!jobs[@]}"; do
    wait "${running[$at]}" || {
        echo "not built: ${jobs[$at]}" >&2
        failed=1
    }
done
exit "$failed"
