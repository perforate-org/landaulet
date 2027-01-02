/* More functions that cost more than they declare on some inputs, or never do, written once the search
 * was right about all in `adversaries.c`. What it found the first time is in
 * `crates/cli/tests/adversaries.md`.
 *
 *     gcc -std=c11 -O2 -g -Ic c/examples/adversaries_more.c -o /tmp/adversaries_more -lm
 *     landaulet measure --search -- /tmp/adversaries_more
 */

#include "landaulet.h"

#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

static uint32_t draw(uint32_t *state) {
    *state = *state * 1664525U + 1013904223U;
    return *state >> 12;
}

static size_t smaller(size_t a, size_t b) { return a < b ? a : b; }

/* ---- Numbers, which lie behind the structure itself. ---- */

typedef struct {
    uint32_t n;
    int32_t *room;
    int32_t *given;
} ints;

static ints *ints_of(const landaulet_sizes *sizes) {
    ints *of = (ints *)malloc(sizeof(ints));
    of->n = (uint32_t)landaulet_size_count(sizes, "n");
    of->room = (int32_t *)calloc(of->n, sizeof(int32_t));
    of->given = (int32_t *)malloc(of->n * sizeof(int32_t));
    return of;
}

static void *build_any(const landaulet_sizes *sizes) {
    ints *of = ints_of(sizes);
    uint32_t state = of->n;
    for (uint32_t at = 0; at < of->n; ++at) {
        of->given[at] = (int32_t)draw(&state);
    }
    return of;
}

/* In order but for a few neighbours. */
static void *build_nearly_sorted(const landaulet_sizes *sizes) {
    ints *of = ints_of(sizes);
    for (uint32_t at = 0; at < of->n; ++at) {
        of->given[at] = (int32_t)(at ^ 1U);
    }
    return of;
}

static void *build_evenly(const landaulet_sizes *sizes) {
    ints *of = ints_of(sizes);
    for (uint32_t at = 0; at < of->n; ++at) {
        of->given[at] = (int32_t)(at * 10);
    }
    return of;
}

static void drop_ints(void *input) {
    ints *of = (ints *)input;
    free(of->room);
    free(of->given);
    free(of);
}

static int32_t *copied(const ints *of) {
    memcpy(of->room, of->given, of->n * sizeof(int32_t));
    return of->room;
}

static void swap(int32_t *a, int32_t *b) {
    const int32_t held = *a;
    *a = *b;
    *b = held;
}

/* The one in the middle, had they been in order, by parting them around the last. */
static void middle(void *input) {
    const ints *of = (const ints *)input;
    int32_t *const values = copied(of);
    size_t from = 0;
    size_t to = of->n;
    while (to - from > 1) {
        size_t place = from;
        for (size_t at = from; at + 1 < to; ++at) {
            if (values[at] < values[to - 1]) {
                swap(&values[place++], &values[at]);
            }
        }
        swap(&values[place], &values[to - 1]);
        if (place == of->n / 2) {
            break;
        }
        if (place < of->n / 2) {
            from = place + 1;
        } else {
            to = place;
        }
    }
    LANDAULET_BLACK_BOX(values[of->n / 2]);
}

/* Cheap as long as they are nearly in order. */
static void insert_each(void *input) {
    const ints *of = (const ints *)input;
    int32_t *const values = copied(of);
    for (size_t end = 1; end < of->n; ++end) {
        for (size_t at = end; at > 0 && values[at - 1] > values[at]; --at) {
            swap(&values[at - 1], &values[at]);
        }
    }
    LANDAULET_BLACK_BOX(values[0]);
}

/* Guesses where a number is by how large it is. */
static void search_by_guess(void *input) {
    const ints *of = (const ints *)input;
    const int32_t *const values = of->given;
    const int64_t sought = values[of->n - 2];
    int64_t from = 0;
    int64_t to = (int64_t)of->n - 1;
    while (from < to && values[from] < sought && values[from] < values[to]) {
        const int64_t by = (sought - values[from]) * (to - from) / (values[to] - values[from]);
        if (values[from + by] >= sought) {
            // What is behind it is no smaller, and what is before it was guessed to be.
            to = from + by;
            while (to > from && values[to - 1] >= sought) {
                --to;
            }
            break;
        }
        from += by + 1;
    }
    LANDAULET_BLACK_BOX(to);
}

/* Halves, whatever is there. */
static void search_by_halves(void *input) {
    const ints *of = (const ints *)input;
    size_t from = 0;
    size_t count = of->n;
    while (count > 0) {
        const size_t half = count / 2;
        if (of->given[from + half] < of->given[of->n / 3]) {
            from += half + 1;
            count -= half + 1;
        } else {
            count = half;
        }
    }
    LANDAULET_BLACK_BOX(from);
}

static void merge_sort(void *input) {
    const ints *of = (const ints *)input;
    int32_t *from = copied(of);
    int32_t *to = (int32_t *)malloc(of->n * sizeof(int32_t));
    int32_t *const own = to;
    for (size_t width = 1; width < of->n; width *= 2) {
        for (size_t start = 0; start < of->n; start += 2 * width) {
            const size_t half = smaller(start + width, of->n);
            const size_t end = smaller(start + 2 * width, of->n);
            size_t a = start;
            size_t b = half;
            for (size_t at = start; at < end; ++at) {
                const bool is_first = a < half && (b == end || from[a] <= from[b]);
                to[at] = is_first ? from[a++] : from[b++];
            }
        }
        int32_t *const held = from;
        from = to;
        to = held;
    }
    LANDAULET_BLACK_BOX(from[0]);
    free(own);
}

/* The largest rectangle under the numbers. Each is put on the stack and taken from it once. */
static void largest_rectangle(void *input) {
    const ints *of = (const ints *)input;
    int32_t *const open = of->room;
    size_t count = 0;
    int64_t best = 0;
    for (size_t at = 0; at <= of->n; ++at) {
        const int32_t height = at < of->n ? of->given[at] : -1;
        while (count > 0 && of->given[open[count - 1]] >= height) {
            const int64_t tall = of->given[open[--count]];
            const size_t wide = count == 0 ? at : at - (size_t)open[count - 1] - 1;
            best = tall * (int64_t)wide > best ? tall * (int64_t)wide : best;
        }
        if (at < of->n) {
            open[count++] = (int32_t)at;
        }
    }
    LANDAULET_BLACK_BOX(best);
}

/* ---- A table whose slots each hold a list. ---- */

typedef struct entry {
    uint32_t key;
    struct entry *next;
} entry;

static void fill_table(void *input) {
    const ints *of = (const ints *)input;
    entry **const slots = (entry **)calloc(of->n, sizeof(entry *));
    entry *const entries = (entry *)malloc(of->n * sizeof(entry));
    size_t count = 0;
    for (size_t at = 0; at < of->n; ++at) {
        const uint32_t key = (uint32_t)of->given[at];
        entry **slot = &slots[key % of->n];
        while (*slot != NULL && (*slot)->key != key) {
            slot = &(*slot)->next;
        }
        if (*slot == NULL) {
            entries[count] = (entry){.key = key, .next = NULL};
            *slot = &entries[count++];
        }
    }
    LANDAULET_BLACK_BOX(count);
    free(entries);
    free(slots);
}

/* ---- Two texts that end with a zero. ---- */

typedef struct {
    char *text;
    char *sought;
} texts;

static void *build_texts(const landaulet_sizes *sizes) {
    const size_t n = landaulet_size_count(sizes, "n");
    texts *of = (texts *)malloc(sizeof(texts));
    of->text = (char *)calloc(n + 1, 1);
    of->sought = (char *)calloc(n / 4 + 1, 1);
    uint32_t state = (uint32_t)n;
    for (size_t at = 0; at < n; ++at) {
        of->text[at] = (char)('a' + draw(&state) % 26);
    }
    for (size_t at = 0; at < n / 4; ++at) {
        of->sought[at] = (char)('a' + draw(&state) % 26);
    }
    return of;
}

static void drop_texts(void *input) {
    texts *of = (texts *)input;
    free(of->text);
    free(of->sought);
    free(of);
}

static void find_text(void *input) {
    const texts *of = (const texts *)input;
    const char *from = of->text;
    for (; *from != '\0'; ++from) {
        size_t same = 0;
        while (of->sought[same] != '\0' && from[same] == of->sought[same]) {
            ++same;
        }
        if (of->sought[same] == '\0') {
            break;
        }
    }
    LANDAULET_BLACK_BOX(from - of->text);
}

/* How many letters have to be changed, put in or left out to make one of the other. */
static void distance(void *input) {
    const texts *of = (const texts *)input;
    const size_t wide = strlen(of->sought);
    size_t *const row = (size_t *)malloc((wide + 1) * sizeof(size_t));
    for (size_t at = 0; at <= wide; ++at) {
        row[at] = at;
    }
    for (const char *letter = of->text; *letter != '\0'; ++letter) {
        size_t before = row[0]++;
        for (size_t at = 1; at <= wide; ++at) {
            const size_t changed = before + (*letter == of->sought[at - 1] ? 0 : 1);
            before = row[at];
            row[at] = smaller(changed, smaller(row[at], row[at - 1]) + 1);
        }
    }
    LANDAULET_BLACK_BOX(row[wide]);
    free(row);
}

/* ---- Jobs in an array of structures, in room for more than there are. ---- */

typedef struct {
    int32_t start;
    int32_t end;
    double worth;
} job;

typedef struct {
    size_t capacity;
    size_t used;
    job *jobs;
} plan;

static void *build_plan(const landaulet_sizes *sizes) {
    plan *of = (plan *)malloc(sizeof(plan));
    of->used = landaulet_size_count(sizes, "n");
    of->capacity = 2 * of->used;
    of->jobs = (job *)calloc(of->capacity, sizeof(job));
    uint32_t state = 77;
    for (size_t at = 0; at < of->used; ++at) {
        const int32_t start = (int32_t)(at * 100 + draw(&state) % 50);
        of->jobs[at] = (job){.start = start, .end = start + 120, .worth = 1.5};
    }
    return of;
}

static void drop_plan(void *input) {
    plan *of = (plan *)input;
    free(of->jobs);
    free(of);
}

/* How many of the jobs after each start before it ends. They are in the order in which they start. */
static void conflicts(void *input) {
    const plan *of = (const plan *)input;
    size_t count = 0;
    for (size_t at = 0; at < of->used; ++at) {
        for (size_t later = at + 1;
             later < of->used && of->jobs[later].start < of->jobs[at].end; ++later) {
            ++count;
        }
    }
    LANDAULET_BLACK_BOX(count);
}

static void worth(void *input) {
    const plan *of = (const plan *)input;
    double sum = 0;
    for (size_t at = 0; at < of->used; ++at) {
        sum += of->jobs[at].worth * (of->jobs[at].end - of->jobs[at].start);
    }
    LANDAULET_BLACK_BOX(sum);
}

/* ---- */

static landaulet_bench bench(const char *name, const char *cost, landaulet_build_fn *build,
                             landaulet_state_fn *work, landaulet_state_fn *drop) {
    return (landaulet_bench){
        .name = name,
        .cost = cost,
        .points = landaulet_points_doubling("n", 16, 256),
        .rounds = 4,
        .build = build,
        .work = work,
        .drop = drop,
    };
}

static void beaten(landaulet_suite *suite, landaulet_bench bench) {
    landaulet_suite_add(suite, bench);
}

static void holds(landaulet_suite *suite, landaulet_bench bench) {
    landaulet_suite_add(suite, bench);
}

int main(int argc, char **argv) {
    landaulet_suite suite;
    landaulet_suite_init(&suite);
    beaten(&suite, bench("middle", "n", build_any, middle, drop_ints));
    beaten(&suite, bench("insert_each", "n", build_nearly_sorted, insert_each, drop_ints));
    beaten(&suite, bench("search_by_guess", "log(n)", build_evenly, search_by_guess, drop_ints));
    beaten(&suite, bench("fill_table", "n", build_any, fill_table, drop_ints));
    beaten(&suite, bench("find_text", "n", build_texts, find_text, drop_texts));
    beaten(&suite, bench("conflicts", "n", build_plan, conflicts, drop_plan));
    holds(&suite, bench("search_by_halves", "log(n)", build_evenly, search_by_halves, drop_ints));
    holds(&suite, bench("merge_sort", "n * log(n)", build_any, merge_sort, drop_ints));
    holds(&suite, bench("largest_rectangle", "n", build_any, largest_rectangle, drop_ints));
    holds(&suite, bench("distance", "n^2", build_texts, distance, drop_texts));
    holds(&suite, bench("worth", "n", build_plan, worth, drop_plan));
    int code = landaulet_suite_main(&suite, argc, argv);
    landaulet_suite_free(&suite);
    return code;
}
