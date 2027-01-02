/* Functions that are given a secret: some do the same whatever it is, and others give it away by what
 * they do. landaulet finds out which.
 *
 *     gcc -std=c11 -O2 -g -Ic c/examples/secrets.c -o /tmp/secrets -lm
 *     landaulet measure -- /tmp/secrets
 */

#include "landaulet.h"

#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

/* Landaulet looks at what the function is given, so that the compiler is not to put it into its
 * callers. */
#define APART __attribute__((noinline))

/* Keeps the compiler from finding out what a number may be, and so from making a branch of it. */
static inline uint64_t hidden(uint64_t value) {
    __asm__("" : "+r"(value));
    return value;
}

typedef struct {
    uint8_t *key;
    uint8_t *guess;
    size_t n;
} compared;

static void fill(uint8_t *bytes, size_t n, uint8_t seed) {
    for (size_t at = 0; at < n; ++at) {
        bytes[at] = seed;
        seed = (uint8_t)(seed * 141 + 59);
    }
}

static void *build_compared(const landaulet_sizes *sizes) {
    compared *of = (compared *)malloc(sizeof(compared));
    of->n = landaulet_size_count(sizes, "n");
    of->key = (uint8_t *)malloc(of->n);
    of->guess = (uint8_t *)malloc(of->n);
    fill(of->key, of->n, 1);
    fill(of->guess, of->n, 2);
    return of;
}

static void drop_compared(void *input) {
    compared *of = (compared *)input;
    free(of->key);
    free(of->guess);
    free(of);
}

/* Stops at the first byte that is wrong: who tries one after the other finds them all. */
APART static bool equal_up_to_the_first_other(const uint8_t *key, const uint8_t *guess, size_t n) {
    for (size_t at = 0; at < n; ++at) {
        if (key[at] != guess[at]) {
            return false;
        }
    }
    return true;
}

/* The same by the standard library. */
APART static bool equal_by_memcmp(const uint8_t *key, const uint8_t *guess, size_t n) {
    return memcmp(key, guess, n) == 0;
}

/* Looks at all bytes, whatever they are. */
APART static bool equal_in_all(const uint8_t *key, const uint8_t *guess, size_t n) {
    uint8_t differ = 0;
    for (size_t at = 0; at < n; ++at) {
        differ |= key[at] ^ guess[at];
    }
    return differ == 0;
}

static void work_first_other(void *input) {
    compared *of = (compared *)input;
    LANDAULET_BLACK_BOX(equal_up_to_the_first_other(of->key, of->guess, of->n));
}

static void work_memcmp(void *input) {
    compared *of = (compared *)input;
    LANDAULET_BLACK_BOX(equal_by_memcmp(of->key, of->guess, of->n));
}

static void work_in_all(void *input) {
    compared *of = (compared *)input;
    LANDAULET_BLACK_BOX(equal_in_all(of->key, of->guess, of->n));
}

/* A table that lies in the input itself. */
typedef struct {
    uint8_t table[256];
    uint8_t *key;
    size_t n;
} substituted;

static void *build_substituted(const landaulet_sizes *sizes) {
    substituted *of = (substituted *)malloc(sizeof(substituted));
    of->n = landaulet_size_count(sizes, "n");
    of->key = (uint8_t *)malloc(of->n);
    fill(of->key, of->n, 1);
    fill(of->table, sizeof(of->table), 7);
    return of;
}

static void drop_substituted(void *input) {
    substituted *of = (substituted *)input;
    free(of->key);
    free(of);
}

/* Where it reads is what it is given. */
APART static void substitute(uint8_t *key, size_t n, const uint8_t table[256]) {
    for (size_t at = 0; at < n; ++at) {
        key[at] = table[key[at]];
    }
}

/* Reads the whole table for each byte. */
APART static void substitute_by_reading_all(uint8_t *key, size_t n, const uint8_t table[256]) {
    for (size_t at = 0; at < n; ++at) {
        uint8_t found = 0;
        for (uint32_t entry = 0; entry < 256; ++entry) {
            uint32_t is_it = ((entry ^ key[at]) - 1) >> 8;
            found |= (uint8_t)(is_it & table[entry]);
        }
        key[at] = found;
    }
}

static void work_substitute(void *input) {
    substituted *of = (substituted *)input;
    substitute(of->key, of->n, of->table);
}

static void work_reading_all(void *input) {
    substituted *of = (substituted *)input;
    substitute_by_reading_all(of->key, of->n, of->table);
}

typedef struct {
    uint64_t base;
    uint64_t exponent;
    uint32_t bits;
} raised;

static void *build_raised(const landaulet_sizes *sizes) {
    raised *of = (raised *)malloc(sizeof(raised));
    of->base = 3;
    of->exponent = 0xb;
    of->bits = (uint32_t)landaulet_size_count(sizes, "bits");
    return of;
}

static const uint64_t k_prime = 4294967291;

/* Multiplies where a bit is set. */
APART static uint64_t power(uint64_t base, uint64_t exponent, uint32_t bits) {
    uint64_t result = 1;
    for (uint32_t bit = 0; bit < bits; ++bit) {
        if (hidden(exponent >> bit) & 1) {
            result = result * base % k_prime;
        }
        base = base * base % k_prime;
    }
    return result;
}

/* Multiplies in any case, and then takes one or the other by a mask. */
APART static uint64_t power_always(uint64_t base, uint64_t exponent, uint32_t bits) {
    uint64_t result = 1;
    for (uint32_t bit = 0; bit < bits; ++bit) {
        uint64_t mask = -hidden(exponent >> bit & 1);
        uint64_t product = result * base % k_prime;
        result = (product & mask) | (result & ~mask);
        base = base * base % k_prime;
    }
    return result;
}

static void work_power(void *input) {
    raised *of = (raised *)input;
    LANDAULET_BLACK_BOX(power(of->base, of->exponent, of->bits));
}

static void work_power_always(void *input) {
    raised *of = (raised *)input;
    LANDAULET_BLACK_BOX(power_always(of->base, of->exponent, of->bits));
}

/* As many as the run says, with nothing else in the input. */
static void *build_poly(const landaulet_sizes *sizes) {
    size_t n = landaulet_size_count(sizes, "n");
    uint32_t *poly = (uint32_t *)malloc(n * sizeof(uint32_t));
    for (size_t at = 0; at < n; ++at) {
        poly[at] = (uint32_t)(at * 97 % 3329);
    }
    return poly;
}

/* Divides what is secret: many a processor takes longer for some numbers. This gave keys of Kyber
 * away. */
APART static void compress(uint32_t *poly, uint32_t by) {
    for (size_t at = 0; at < 8; ++at) {
        poly[at] = ((poly[at] << 1) + by / 2) / by & 1;
    }
}

/* The same by a product and a shift. */
APART static void compress_by_shifting(uint32_t *poly) {
    for (size_t at = 0; at < 8; ++at) {
        uint64_t product = (uint64_t)((poly[at] << 1) + 1664) * 80635;
        poly[at] = (uint32_t)(product >> 28) & 1;
    }
}

static void work_compress(void *input) {
    uint32_t *poly = (uint32_t *)input;
    compress(poly, (uint32_t)hidden(3329));
}

static void work_compress_by_shifting(void *input) {
    uint32_t *poly = (uint32_t *)input;
    compress_by_shifting(poly);
}

/* What went wrong, the last few times: each one is written in another place than the one before, so that
 * no two calls in a row do the same. */
static struct {
    uint32_t why[16];
    size_t next;
} k_wrong;

static void wrong(uint32_t why) {
    k_wrong.why[k_wrong.next] = why;
    k_wrong.next = (k_wrong.next + 1) % 16;
}

/* Says at which byte the first other one is, as the padding of RSA was once checked. */
APART static bool equal_or_wrong(const uint8_t *key, const uint8_t *guess, size_t n) {
    for (size_t at = 0; at < n; ++at) {
        if (key[at] != guess[at]) {
            wrong((uint32_t)at);
            return false;
        }
    }
    return true;
}

/* Says something each time, and only that it was looked at. */
APART static bool equal_and_told(const uint8_t *key, const uint8_t *guess, size_t n) {
    bool equal = equal_in_all(key, guess, n);
    wrong(1);
    return equal;
}

static void work_or_wrong(void *input) {
    compared *of = (compared *)input;
    LANDAULET_BLACK_BOX(equal_or_wrong(of->key, of->guess, of->n));
}

static void work_and_told(void *input) {
    compared *of = (compared *)input;
    LANDAULET_BLACK_BOX(equal_and_told(of->key, of->guess, of->n));
}

static landaulet_bench bench(const char *name, const char *cost, landaulet_build_fn *build,
                             landaulet_state_fn *work, landaulet_state_fn *drop) {
    return (landaulet_bench){
        .name = name,
        .cost = cost,
        .points = landaulet_points_doubling("n", 8, 128),
        .build = build,
        .work = work,
        .drop = drop,
    };
}

static landaulet_bench with_exponent(const char *name, landaulet_state_fn *work) {
    return (landaulet_bench){
        .name = name,
        .cost = "bits, constant_time: exponent",
        .points = landaulet_points_doubling("bits", 4, 32),
        .build = build_raised,
        .work = work,
        .drop = free,
    };
}

int main(int argc, char **argv) {
    static const char k_key[] = "n, constant_time: key";
    static const char k_poly[] = "1, constant_time: poly";
    const landaulet_bench benches[] = {
        bench("equal_up_to_the_first_other", k_key, build_compared, work_first_other, drop_compared),
        bench("equal_by_memcmp", k_key, build_compared, work_memcmp, drop_compared),
        bench("equal_in_all", k_key, build_compared, work_in_all, drop_compared),
        bench("substitute", k_key, build_substituted, work_substitute, drop_substituted),
        bench("substitute_by_reading_all", k_key, build_substituted, work_reading_all,
              drop_substituted),
        with_exponent("power", work_power),
        with_exponent("power_always", work_power_always),
        bench("compress", k_poly, build_poly, work_compress, free),
        bench("compress_by_shifting", k_poly, build_poly, work_compress_by_shifting, free),
        bench("equal_or_wrong", k_key, build_compared, work_or_wrong, drop_compared),
        bench("equal_and_told", k_key, build_compared, work_and_told, drop_compared),
    };
    landaulet_suite suite;
    landaulet_suite_init(&suite);
    for (size_t at = 0; at < sizeof(benches) / sizeof(benches[0]); ++at) {
        landaulet_suite_add(&suite, benches[at]);
    }
    int code = landaulet_suite_main(&suite, argc, argv);
    landaulet_suite_free(&suite);
    return code;
}
