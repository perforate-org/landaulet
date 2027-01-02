/* Header-only C11 driver library for landaulet.
 *
 * Speaks the landaulet driver protocol (`describe`, `run`, `batch`) with zero external
 * dependencies. Compile with `-std=c11 -O2 -g` so Callgrind and landaulet's binary-normalized
 * incremental cache can identify every function cleanly.
 */

#ifndef LANDAULET_H
#define LANDAULET_H

#include "landaulet/input.h"
#include "landaulet/metrics.h"
#include "landaulet/parse.h"
#include "landaulet/protocol.h"
#include "landaulet/search.h"
#include "landaulet/states.h"

#if defined(__GNUC__) || defined(__clang__)
__attribute__((noinline))
#endif
static void landaulet_batch_boundary(void) {
#if defined(__GNUC__) || defined(__clang__)
    __asm__ __volatile__("" ::: "memory");
#endif
}

/* Prevents the compiler from optimizing away a value produced by the measured function. */
#if defined(__GNUC__) || defined(__clang__)
#define LANDAULET_BLACK_BOX(value)                          \
    do {                                                    \
        __typeof__(value) landaulet_bb_ = (value);          \
        __asm__ __volatile__("" : "+r,m"(landaulet_bb_) :: "memory"); \
    } while (0)
#else
#define LANDAULET_BLACK_BOX(value)                          \
    do {                                                    \
        volatile unsigned char landaulet_bb_ = (unsigned char)(value); \
        (void)landaulet_bb_;                                \
    } while (0)
#endif

typedef struct {
    const char *name;
    const char *cost;
    uint32_t rounds;
    landaulet_points points;
    landaulet_points worst_points;
    const char *row_size;
    uint32_t row_calls;
    landaulet_build_fn *build;
    landaulet_build_fn *worst_build;
    void *(*empty)(void);
    landaulet_state_fn *fresh;
    landaulet_state_fn *work;
    landaulet_state_fn *drop;
} landaulet_bench;

typedef struct {
    landaulet_bench *items;
    size_t len;
    size_t cap;
} landaulet_suite;

static inline void landaulet_suite_init(landaulet_suite *suite) {
    suite->items = NULL;
    suite->len = 0;
    suite->cap = 0;
}

static inline void landaulet_suite_add(landaulet_suite *suite, landaulet_bench bench) {
    if (bench.rounds == 0) {
        bench.rounds = 128;
    }
    if (suite->len == suite->cap) {
        suite->items =
            (landaulet_bench *)landaulet_grow(suite->items, &suite->cap, sizeof(landaulet_bench));
    }
    suite->items[suite->len++] = bench;
}

static inline void landaulet_suite_free(landaulet_suite *suite) {
    for (size_t i = 0; i < suite->len; ++i) {
        landaulet_points_free(&suite->items[i].points);
        landaulet_points_free(&suite->items[i].worst_points);
    }
    free(suite->items);
    suite->items = NULL;
    suite->len = 0;
    suite->cap = 0;
}

static inline void landaulet_write_bench(FILE *out, const landaulet_bench *b) {
    fputs("{\"name\":", out);
    landaulet_write_json_str(out, b->name);
    fputs(",\"cost\":", out);
    landaulet_write_json_str(out, b->cost);
    fprintf(out, ",\"rounds\":%u,\"points\":", b->rounds);
    landaulet_write_points(out, &b->points);
    if (b->worst_points.len > 0) {
        fputs(",\"worst_points\":", out);
        landaulet_write_points(out, &b->worst_points);
    }
    if (b->row_size != NULL && b->row_calls > 0) {
        fputs(",\"row\":{\"size\":", out);
        landaulet_write_json_str(out, b->row_size);
        fprintf(out, ",\"calls\":%u}", b->row_calls);
    }
    fputc('}', out);
}

static inline void landaulet_suite_describe(const landaulet_suite *suite, FILE *out) {
    fputs("{\"language\":\"c\",\"functions\":[", out);
    for (size_t i = 0; i < suite->len; ++i) {
        if (i > 0) {
            fputc(',', out);
        }
        landaulet_write_bench(out, &suite->items[i]);
    }
    fputs("],\"batch_marker\":\"*landaulet_batch_boundary*\",\"input_marker\":\"landaulet_input\","
          "\"counter\":\"driver\"}\n", out);
}

static inline const landaulet_bench *landaulet_suite_find(const landaulet_suite *suite,
                                                          const char *name) {
    for (size_t i = 0; i < suite->len; ++i) {
        if (strcmp(suite->items[i].name, name) == 0) {
            return &suite->items[i];
        }
    }
    fprintf(stderr, "landaulet: unknown function: %s\n", name);
    exit(1);
}

static inline void *landaulet_make_state(const landaulet_bench *b, const landaulet_request *req) {
    if (req->which == LANDAULET_CASE_WORST && b->worst_build != NULL) {
        return b->worst_build(&req->sizes);
    }
    if (req->which == LANDAULET_CASE_AMORTIZED && b->empty != NULL) {
        return b->empty();
    }
    return b->build(&req->sizes);
}

/* Shows the state to landaulet once it is ready, and puts into it what the run asks for. */
static inline void landaulet_make_ready(const landaulet_bench *b,
                                        void *state,
                                        const landaulet_patches *with) {
    if (b->fresh != NULL) {
        b->fresh(state);
    }
    landaulet_input(state, b->work, b->fresh, b->build, b->drop);
    if (with->is_given) {
        landaulet_put(state, with);
        /* As it is now: from here on nothing but the function is at work. */
        landaulet_input(state, b->work, b->fresh, b->build, b->drop);
    }
}

static inline void landaulet_run_request(const landaulet_suite *suite,
                                         const landaulet_request *req,
                                         bool marked) {
    const landaulet_bench *b = landaulet_suite_find(suite, req->name);
    void *state = landaulet_make_state(b, req);
    if (marked && req->with.is_given) {
        landaulet_tidy_up();
    }
    if (marked) {
        landaulet_batch_boundary();
    }
    for (uint32_t i = 0; i < req->rounds; ++i) {
        landaulet_make_ready(b, state, &req->with);
        if (landaulet_is_counting()) {
            landaulet_forget_states();
            landaulet_forget_nodes();
        }
        if (req->part == LANDAULET_PART_WORK) {
            b->work(state);
        }
    }
    if (marked) {
        landaulet_batch_boundary();
    }
    if (b->drop != NULL) {
        b->drop(state);
    }
}

static inline landaulet_request landaulet_parse_batch_run(const landaulet_tokens *toks) {
    if (toks->len == 0 || strcmp(toks->items[0], "run") != 0) {
        fprintf(stderr, "landaulet: batch line must start with \"run\"\n");
        exit(1);
    }
    return landaulet_parse_request((const char *const *)&toks->items[1], toks->len - 1);
}

typedef struct {
    landaulet_tokens toks;
    landaulet_request req;
} landaulet_planned;

static inline void landaulet_run_batch(const landaulet_suite *suite, FILE *in) {
    size_t len = 0;
    size_t cap = 0;
    landaulet_planned *plan = NULL;
    char *line = NULL;
    size_t line_cap = 0;
    while (landaulet_read_line(in, &line, &line_cap)) {
        if (*landaulet_skip_ws(line) == '\0') {
            continue;
        }
        if (len == cap) {
            plan = (landaulet_planned *)landaulet_grow(plan, &cap, sizeof(landaulet_planned));
        }
        plan[len].toks = landaulet_parse_batch_line(line);
        plan[len].req = landaulet_parse_batch_run(&plan[len].toks);
        ++len;
    }
    for (size_t i = 0; i < len; ++i) {
        /* In one place, as it is read during the run too. */
        landaulet_request req = plan[i].req;
        landaulet_run_request(suite, &req, true);
    }
    /* All that was read is kept until the end. Small gaps in memory would be filled in turn, so that
     * the same input lay elsewhere each time. */
    for (size_t i = 0; i < len; ++i) {
        landaulet_request_free(&plan[i].req);
        landaulet_tokens_free(&plan[i].toks);
    }
    free(plan);
    free(line);
}

static inline void landaulet_count_request(const landaulet_suite *suite,
                                           const landaulet_request *req,
                                           FILE *out) {
    landaulet_metric_bag bag = {{NULL}, {0}, 0};
    landaulet_metric_bag **slot = landaulet_active_metrics();
    landaulet_metric_bag *previous = *slot;
    *slot = &bag;
    landaulet_run_request(suite, req, false);
    landaulet_forget_states();
    landaulet_forget_nodes();
    *slot = previous;
    uint64_t default_instructions = req->part == LANDAULET_PART_WORK ? (uint64_t)req->rounds : 0;
    landaulet_write_counted_json(out, default_instructions, &bag);
}

static inline int landaulet_suite_answer(const landaulet_suite *suite,
                                         int argc,
                                         const char *const *argv,
                                         FILE *out,
                                         FILE *in) {
    if (argc < 1) {
        fprintf(stderr, "landaulet: usage: describe | run ... | count ... | batch\n");
        return 1;
    }
    if (strcmp(argv[0], "describe") == 0) {
        landaulet_suite_describe(suite, out);
    } else if (strcmp(argv[0], "run") == 0 || strcmp(argv[0], "count") == 0) {
        landaulet_request req = landaulet_parse_request(argv + 1, (size_t)(argc - 1));
        if (argv[0][0] == 'c') {
            landaulet_count_request(suite, &req, out);
        } else {
            landaulet_run_request(suite, &req, false);
        }
        landaulet_request_free(&req);
    } else if (strcmp(argv[0], "batch") == 0) {
        landaulet_run_batch(suite, in);
    } else {
        fprintf(stderr, "landaulet: unknown command: %s\n", argv[0]);
        return 1;
    }
    return 0;
}

static inline int landaulet_suite_main(const landaulet_suite *suite, int argc, char **argv) {
    return landaulet_suite_answer(suite, argc - 1, (const char *const *)(argv + 1), stdout, stdin);
}

#endif /* LANDAULET_H */
