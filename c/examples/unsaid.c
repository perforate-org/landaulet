/* Recursions that say nothing of what they do: landaulet finds out what they solve again and what
 * they search in vain.
 *
 *     gcc -std=c11 -O2 -g -Ic c/examples/unsaid.c -o /tmp/unsaid -lm
 *     landaulet measure -- /tmp/unsaid
 */

#include "landaulet.h"

#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    size_t n;
    int *steps;
    /* What each length sells for at best, 0 where that is not known. */
    uint64_t *kept;
} state_t;

static uint64_t fibonacci(uint64_t n) {
    return n < 2 ? n : fibonacci(n - 1) + fibonacci(n - 2);
}

/* The most that a rod sells for, cut up. */
static uint64_t cut(size_t left, uint64_t *kept) {
    if (left == 0 || kept[left] != 0) {
        return kept[left];
    }
    uint64_t best = 0;
    for (size_t first = 1; first <= left; ++first) {
        uint64_t price = 1 + first * first * 31 % 101;
        uint64_t all = price + cut(left - first, kept);
        best = all > best ? all : best;
    }
    kept[left] = best;
    return best;
}

/* Whether some of the steps add up to what is left, found by trying all. */
static bool reach(const int *steps, size_t count, int left) {
    if (count == 0) {
        return left == 0;
    }
    return reach(steps + 1, count - 1, left - steps[0]) || reach(steps + 1, count - 1, left);
}

static void *build(const landaulet_sizes *sizes) {
    state_t *state = (state_t *)malloc(sizeof(state_t));
    state->n = landaulet_size_count(sizes, "n");
    state->steps = (int *)malloc((state->n + 1) * sizeof(int));
    for (size_t i = 0; i < state->n; ++i) {
        state->steps[i] = 2;
    }
    /* Only the last step fits. */
    state->steps[state->n] = 1;
    state->kept = (uint64_t *)calloc(state->n + 1, sizeof(uint64_t));
    return state;
}

static void forget(void *of) {
    state_t *state = (state_t *)of;
    memset(state->kept, 0, (state->n + 1) * sizeof(uint64_t));
}

static void drop(void *of) {
    state_t *state = (state_t *)of;
    free(state->steps);
    free(state->kept);
    free(state);
}

static void work_fibonacci(void *of) {
    uint64_t found = fibonacci(((state_t *)of)->n);
    LANDAULET_BLACK_BOX(found);
}

static void work_cut(void *of) {
    state_t *state = (state_t *)of;
    uint64_t best = cut(state->n, state->kept);
    LANDAULET_BLACK_BOX(best);
}

static void work_reach(void *of) {
    state_t *state = (state_t *)of;
    bool found = reach(state->steps, state->n + 1, 1);
    LANDAULET_BLACK_BOX(found);
}

static landaulet_points every(size_t from, size_t to, size_t step) {
    landaulet_points points = {NULL, 0, 0};
    for (size_t n = from; n <= to; n += step) {
        landaulet_sizes sizes = {{NULL}, {0.0}, 0};
        landaulet_sizes_set(&sizes, "n", (double)n);
        landaulet_points_push(&points, sizes);
    }
    return points;
}

int main(int argc, char **argv) {
    landaulet_suite suite;
    landaulet_suite_init(&suite);

    const landaulet_bench benches[] = {
        {"fibonacci", "1.618^n", 1, every(6, 20, 2), {0}, NULL, 0,
         build, NULL, NULL, NULL, work_fibonacci, drop},
        {"cut", "n^2", 1, every(8, 40, 4), {0}, NULL, 0,
         build, NULL, NULL, forget, work_cut, drop},
        {"reach", "2^n", 1, every(4, 12, 1), {0}, NULL, 0,
         build, NULL, NULL, NULL, work_reach, drop},
    };
    for (size_t i = 0; i < sizeof(benches) / sizeof(benches[0]); ++i) {
        landaulet_suite_add(&suite, benches[i]);
    }

    int code = landaulet_suite_main(&suite, argc, argv);
    landaulet_suite_free(&suite);
    return code;
}
