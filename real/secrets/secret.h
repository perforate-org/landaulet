/* What the drivers here have in common: a secret of so many bytes, as many that are known, and room
 * for what is made of them. */

#ifndef REAL_SECRET_H
#define REAL_SECRET_H

#include "driver.h"

#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    uint8_t *secret;
    uint8_t *known;
    uint8_t *room;
    size_t n;
} given;

static inline void fill(uint8_t *bytes, size_t n, uint8_t seed) {
    for (size_t at = 0; at < n; ++at) {
        bytes[at] = seed;
        seed = (uint8_t)(seed * 141 + 59);
    }
}

static inline given *given_of(size_t n) {
    given *of = (given *)malloc(sizeof(given));
    of->n = n;
    of->secret = (uint8_t *)malloc(n);
    of->known = (uint8_t *)malloc(n);
    of->room = (uint8_t *)calloc(4, n + 16);
    fill(of->secret, n, 1);
    fill(of->known, n, 2);
    return of;
}

static void *build_given(const landaulet_sizes *sizes) {
    return given_of(landaulet_size_count(sizes, "n"));
}

/* Texts, each with a zero at its end. */
typedef struct {
    char *secret;
    char *known;
    size_t n;
} texts;

static inline void *build_texts(const landaulet_sizes *sizes) {
    size_t n = landaulet_size_count(sizes, "n");
    texts *of = (texts *)malloc(sizeof(texts));
    of->n = n;
    of->secret = (char *)malloc(n + 1);
    of->known = (char *)malloc(n + 1);
    for (size_t at = 0; at < n; ++at) {
        of->secret[at] = (char)('a' + at * 7 % 26);
        of->known[at] = (char)('a' + at * 11 % 26);
    }
    of->secret[n] = '\0';
    of->known[n] = '\0';
    return of;
}

static inline void drop_texts(void *input) {
    texts *of = (texts *)input;
    free(of->secret);
    free(of->known);
    free(of);
}

static void drop_given(void *input) {
    given *of = (given *)input;
    free(of->secret);
    free(of->known);
    free(of->room);
    free(of);
}

/* How the cost grows is not what is asked here: only whether the secret changes anything. */
static inline landaulet_bench secret_bench(const char *name, landaulet_points sizes,
                                           landaulet_build_fn *build, landaulet_state_fn *work,
                                           landaulet_state_fn *drop) {
    return (landaulet_bench){
        .name = name,
        .cost = "n^3, constant_time: secret",
        .rounds = 4,
        .points = sizes,
        .build = build,
        .work = work,
        .drop = drop,
    };
}

static inline landaulet_bench on_bytes(const char *name, landaulet_points sizes,
                                       landaulet_state_fn *work) {
    return secret_bench(name, sizes, build_given, work, drop_given);
}

/* RSA's way to fill up a message: 0, 2, what is not 0, 0 and the message. */
static inline void *build_padded(const landaulet_sizes *sizes) {
    given *of = given_of(landaulet_size_count(sizes, "n"));
    of->secret[0] = 0;
    of->secret[1] = 2;
    for (size_t at = 2; at < of->n; ++at) {
        of->secret[at] |= 1;
    }
    of->secret[of->n / 2] = 0;
    return of;
}

#define DOUBLING(from, to) landaulet_points_doubling("n", from, to)

#endif /* REAL_SECRET_H */
