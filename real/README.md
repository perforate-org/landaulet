# Well-known programs in C and C++

How often landaulet is right about code that nobody wrote for it: the check that a
[secret is not given away](../README.md#giving-a-secret-away) and the search for
[dearer inputs](../README.md#dearer-inputs-than-your-own), on versions of well-known libraries with leaks or
slow inputs that have long been known, and on versions without them. What is true of each was taken from what
their projects published, from the source or the machine code, and, for how cmark-gfm grows, from timing it on
texts of up to 400,000 letters.

The drivers are here, and the sources are not. They are fetched from crates.io and PyPI, where packages for
Rust and Python carry them:

```sh
real/fetch.sh /tmp/real        # checks them against sources.sha256
real/build.sh /tmp/real        # needs gcc, clang, make and perl
landaulet measure --batch -- /tmp/real/secrets/openssl-1.1.0h
landaulet measure --batch --search -- /tmp/real/searches/redis-6.2.7
```

CI does not run this. What is said here was found on 2 January 2027 with gcc 13.3 and clang 18 on x86-64
Linux, and another compiler may make other code of the same source.

Landaulet was changed after the first time, because of what it had missed in these very programs. So "now" says
nothing of others. "At first" does, but for a choice of programs that is no sample of any kind.

## Secrets

83 functions, a function counting once for each version and compiler.

| | Gives it away | Found at first | Now | Does not | Right at first | Now |
| --- | --- | --- | --- | --- | --- | --- |
| Functions | 23 | 21 | 23 | 60 | 59 | 60 |

Nothing false was said the first time either. Of the three others, landaulet told that they do not do the same
twice even on the same input, and so nothing of the secret. OpenSSL keeps a list of its last errors, each in
another place, and AES in PyCryptodome does not do the same twice in a row either. Now each secret is tried in
a process of its own then.

| Library | Function | What it does | Found now |
| --- | --- | --- | --- |
| OpenSSL 1.1.0h, without assembly | `RSA_padding_check_PKCS1_type_2` | gives it away | yes, not told at first |
| | `BN_mod_exp_mont_consttime` | gives it away, by branches in `bn_asm.c` | yes |
| | `BN_mod_exp_mont`, `AES_encrypt` | give it away, as is known | yes |
| | `CRYPTO_memcmp` | does the same | right |
| OpenSSL 1.1.1w, without assembly | `RSA_padding_check_PKCS1_type_2` | does the same | right, not told at first |
| | `BN_mod_exp_mont_consttime`, `CRYPTO_memcmp` | do the same | right |
| | `BN_mod_exp_mont`, `AES_encrypt` | give it away, as is known | yes |
| Mbed TLS 2.25.0 | base64, both ways (CVE-2021-24119) | gives it away | yes |
| | `mbedtls_mpi_exp_mod`, AES by tables | give it away | yes |
| Mbed TLS 2.28.10 | base64, both ways | does the same | right |
| | `mbedtls_mpi_exp_mod`, AES by tables | give it away, as its comments say | yes |
| Kyber in PQClean, pqcrypto-kyber 0.7.6 | `poly_tomsg`, `poly_compress`, `polyvec_compress` (KyberSlash) | divide with gcc `-Os`, and with no other of the four builds | yes, and right |
| Kyber in PQClean, pqcrypto-kyber 0.8.1 | the same | do the same | right |
| Both | `poly_frommsg` | branches with clang `-Os` only | yes, and right |
| | `verify` | does the same | right |
| libsecp256k1 of secp256k1-sys 0.8.1 | `secp256k1_ecdh` | branches with gcc 13 and clang 18, put right in 0.3.1 and 0.3.2 | yes |
| | `secp256k1_ec_pubkey_create` | branches with clang 18 only | yes, and right |
| libsecp256k1 of secp256k1-sys 0.9.2 | both | do the same | right |
| libsodium of libsodium-sys 0.2.7 | 9 functions, as `crypto_scalarmult_curve25519` | do the same | right |
| curl 7.88.1 | `Curl_timestrcmp` | does the same | right |
| | `Curl_safecmp` | gives it away, and is not meant for secrets | yes |
| Redis 6.2.7 and 6.2.14 | `time_independent_strcmp` | does the same | right |
| PyCryptodome 3.19.1 | `pkcs1_decode` | does the same | right |
| | `AES_encrypt` | gives it away, by tables | yes, not told at first |
| Crypto++ 5.6.0 | `VerifyBufsEqual` | does the same | right |
| | taking PKCS #1 padding off | gives it away | yes |

## Dearer inputs

39 functions, each declared to cost what it is meant to, or what is known of its worst.

| | Slow on some input | Found | Not settled | Nothing said, or not done | Not slow | Nothing | Not settled | False alarm |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| At first | 17 | 2 | 2 | 13 | 22 | 21 | 0 | 1 |
| Now | 17 | 11 | 4 | 2 | 22 | 13 | 9 | 0 |

| Program | Function | At first | Now |
| --- | --- | --- | --- |
| cmark-gfm 0.29.0.gfm.3 | `processing`: `<?x` again and again | missed | found |
| | `headers` of tables | missed | found |
| | `emphasis`: `*t ` and then `_t*_ ` | not settled | found |
| | `cells` of tables | missed | missed |
| | `www`: links that begin in the middle of a word | missed | found |
| | `references`: `[f]:` and then `[f]` | missed | found |
| | `ends`: `www.` and then `)` | missed | not settled |
| | `urls`: `<http://s` again and again | missed | found |
| Redis 6.2.7 | `stringmatchlen` (CVE-2022-36021) | did not end | found |
| Redis, both | `pqsort`, by an input made for its medians | missed | not settled |
| libgit2 0.24 | `p_fnmatch` | did not end | found |
| klib in htslib 1.18 | `ks_ksmall` | found | found |
| | `kh_put`, on multiples of 65536 | not settled | found |
| Lua 5.1.5 | `table.sort` | found | found |
| robin_map | `insert`, on multiples of 65536 | missed | not settled |
| `std::unordered_set` of GCC | `insert`, on multiples of how many places it has | missed | missed |

The others are not slow: cmark-gfm 0.29.0.gfm.13, where all of the above was put right, `stringmatchlen` of
Redis 6.2.14, `table.sort` of Lua 5.4.6, and sorts that are safe from such.

- At first no text had a mark of Markdown twice in a row, but by chance: letters were sorted. Now pieces of the
  driver's own texts come again and again.
- Many parts of cmark-gfm take hundreds of instructions for each letter. What goes through the rest of the text
  again costs more only from a thousand letters on, and the search ended at 256.
- What explodes follows no formula, and a call that takes 0.1 s takes 5 s in Valgrind.
- The false alarm was `table.sort` of Lua 5.4.6, which chooses by chance only once a part is 128 times as large
  as the other. Up to 256 elements it is as slow as that of Lua 5.1.5.
- "Not settled" became more frequent where nothing is slow, as more inputs are measured that do not quite follow
  a formula. Timed on long texts, none of those of cmark-gfm grows faster than declared.
- The input that `pqsort` is slow on is made by watching what it compares, and the one of `std::unordered_set` is
  known from how many places it has. No recipe of the search does either.

## Where the leaks and slow inputs were published

- Kyber: [KyberSlash](https://kyberslash.cr.yp.to/).
- Mbed TLS: [CVE-2021-24119](https://nvd.nist.gov/vuln/detail/CVE-2021-24119).
- libsecp256k1: [its changelog](https://github.com/bitcoin-core/secp256k1/blob/master/CHANGELOG.md), 0.3.1 and
  0.3.2.
- PyCryptodome: [CVE-2023-52323](https://nvd.nist.gov/vuln/detail/CVE-2023-52323).
- cmark-gfm: [GHSL-2022-088](https://securitylab.github.com/advisories/GHSL-2022-088_cmark-gfm) and
  [CVE-2022-39209](https://nvd.nist.gov/vuln/detail/CVE-2022-39209).
- Redis: [CVE-2022-36021](https://nvd.nist.gov/vuln/detail/CVE-2022-36021).
- Quicksorts: [A Killer Adversary for Quicksort](https://www.cs.dartmouth.edu/~doug/mdmspe.pdf).
