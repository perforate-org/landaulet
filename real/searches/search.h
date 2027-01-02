/* What the drivers here have in common: numbers and texts of a size, drawn anew for each call. */

#ifndef REAL_SEARCH_H
#define REAL_SEARCH_H

#include "driver.h"

#include <stdint.h>
#include <stdlib.h>
#include <string.h>

static inline uint32_t draw(uint32_t *state) {
    *state = *state * 1664525U + 1013904223U;
    return *state >> 12;
}

typedef struct {
    size_t n;
    int *given;
    int *room;
} ints;

static inline void *build_ints(const landaulet_sizes *sizes) {
    ints *of = (ints *)malloc(sizeof(ints));
    of->n = landaulet_size_count(sizes, "n");
    of->given = (int *)malloc(of->n * sizeof(int));
    of->room = (int *)calloc(of->n, sizeof(int));
    uint32_t state = (uint32_t)of->n;
    for (size_t at = 0; at < of->n; ++at) {
        of->given[at] = (int)draw(&state);
    }
    return of;
}

/* The numbers themselves stay as they are given. */
static inline int *copied(const ints *of) {
    memcpy(of->room, of->given, of->n * sizeof(int));
    return of->room;
}

static inline void drop_ints(void *input) {
    ints *of = (ints *)input;
    free(of->given);
    free(of->room);
    free(of);
}

static inline landaulet_bench search_bench(const char *name, const char *cost,
                                           landaulet_build_fn *build, landaulet_state_fn *work,
                                           landaulet_state_fn *drop) {
    return (landaulet_bench){
        .name = name,
        .cost = cost,
        .rounds = 8,
        .points = landaulet_points_doubling("n", 16, 4096),
        .build = build,
        .work = work,
        .drop = drop,
    };
}

#endif /* REAL_SEARCH_H */
