/* A pattern such as `*ab*c*d*`, and a text of the same few letters. */

#ifndef REAL_GLOBS_H
#define REAL_GLOBS_H

#include "search.h"

typedef struct {
    size_t n;
    char *text;
    char *pattern;
} globs;

static inline void *build_globs(const landaulet_sizes *sizes) {
    globs *of = (globs *)malloc(sizeof(globs));
    of->n = landaulet_size_count(sizes, "n");
    const size_t long_ = of->n / 2;
    of->text = (char *)malloc(of->n + 1);
    of->pattern = (char *)malloc(long_ + 1);
    uint32_t state = (uint32_t)of->n;
    for (size_t at = 0; at < of->n; ++at) {
        of->text[at] = (char)('a' + draw(&state) % 4);
    }
    for (size_t at = 0; at < long_; ++at) {
        of->pattern[at] = at % 4 == 0 ? '*' : (char)('a' + draw(&state) % 4);
    }
    of->text[of->n] = '\0';
    of->pattern[long_] = '\0';
    return of;
}

static inline void drop_globs(void *input) {
    globs *of = (globs *)input;
    free(of->text);
    free(of->pattern);
    free(of);
}

/* One that explodes may do so on what the driver makes too, so there is nothing large. */
static inline landaulet_bench glob_bench(const char *name, landaulet_state_fn *match) {
    landaulet_bench bench = search_bench(name, "n^2", build_globs, match, drop_globs);
    bench.points = landaulet_points_doubling("n", 16, 512);
    return bench;
}

#endif /* REAL_GLOBS_H */
