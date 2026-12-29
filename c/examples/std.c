/* C standard library routines, whose costs landaulet brings along:
 *
 *     gcc -std=c11 -O2 -g -Ic c/examples/std.c -o /tmp/c-std -lm
 *     landaulet measure --record crates/cli/costs/c.json -- /tmp/c-std
 */

#include "landaulet.h"

#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    uint64_t state;
} rng_t;

static uint64_t rng_next(rng_t *r) {
    r->state += 0x9e3779b97f4a7c15ULL;
    uint64_t z = (r->state ^ (r->state >> 30)) * 0xbf58476d1ce4e5b9ULL;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebULL;
    return z ^ (z >> 31);
}

static int cmp_u64(const void *a, const void *b) {
    uint64_t x = *(const uint64_t *)a;
    uint64_t y = *(const uint64_t *)b;
    return (x > y) - (x < y);
}

typedef struct {
    uint64_t *data;
    uint64_t *scratch;
    size_t n;
    uint64_t key;
    rng_t rng;
} array_state;

static void *build_array(const landaulet_sizes *sizes) {
    size_t n = landaulet_size_count(sizes, "n");
    array_state *st = (array_state *)malloc(sizeof(array_state));
    st->data = (uint64_t *)malloc(n * sizeof(uint64_t));
    st->scratch = (uint64_t *)malloc(n * sizeof(uint64_t));
    st->n = n;
    st->key = 0;
    st->rng.state = 2;
    rng_t gen = {1};
    for (size_t i = 0; i < n; ++i) {
        st->data[i] = rng_next(&gen);
    }
    return st;
}

static void *build_sorted_array(const landaulet_sizes *sizes) {
    array_state *st = (array_state *)build_array(sizes);
    qsort(st->data, st->n, sizeof(uint64_t), cmp_u64);
    return st;
}

static void drop_array(void *ptr) {
    array_state *st = (array_state *)ptr;
    free(st->data);
    free(st->scratch);
    free(st);
}

static void fresh_reshuffle(void *ptr) {
    array_state *st = (array_state *)ptr;
    for (size_t i = 0; i < st->n; ++i) {
        st->data[i] = rng_next(&st->rng);
    }
}

static void fresh_present_key(void *ptr) {
    array_state *st = (array_state *)ptr;
    st->key = st->data[rng_next(&st->rng) % st->n];
}

static void work_qsort(void *ptr) {
    array_state *st = (array_state *)ptr;
    qsort(st->data, st->n, sizeof(uint64_t), cmp_u64);
}

static void work_bsearch(void *ptr) {
    array_state *st = (array_state *)ptr;
    void *found = bsearch(&st->key, st->data, st->n, sizeof(uint64_t), cmp_u64);
    LANDAULET_BLACK_BOX(found);
}

static void work_memcpy(void *ptr) {
    array_state *st = (array_state *)ptr;
    void *dst = memcpy(st->scratch, st->data, st->n * sizeof(uint64_t));
    LANDAULET_BLACK_BOX(dst);
}

static void work_memmove(void *ptr) {
    array_state *st = (array_state *)ptr;
    void *dst = memmove(st->data + 1, st->data, (st->n - 1) * sizeof(uint64_t));
    LANDAULET_BLACK_BOX(dst);
}

typedef struct {
    char *buf;
    size_t n;
} bytes_state;

static void *build_bytes(const landaulet_sizes *sizes) {
    size_t n = landaulet_size_count(sizes, "n");
    bytes_state *st = (bytes_state *)malloc(sizeof(bytes_state));
    st->buf = (char *)malloc(n + 1);
    memset(st->buf, 'a', n);
    st->buf[n] = '\0';
    st->n = n;
    return st;
}

static void drop_bytes(void *ptr) {
    bytes_state *st = (bytes_state *)ptr;
    free(st->buf);
    free(st);
}

static void work_memchr(void *ptr) {
    bytes_state *st = (bytes_state *)ptr;
    void *found = memchr(st->buf, 'z', st->n);
    LANDAULET_BLACK_BOX(found);
}

static void work_strlen(void *ptr) {
    bytes_state *st = (bytes_state *)ptr;
    size_t len = strlen(st->buf);
    LANDAULET_BLACK_BOX(len);
}

int main(int argc, char **argv) {
    landaulet_suite suite;
    landaulet_suite_init(&suite);

    const landaulet_bench benches[] = {
        {"qsort", "n * log(n)", 4, landaulet_points_doubling("n", 1024, 32768), {0}, NULL, 0,
         build_array, NULL, NULL, fresh_reshuffle, work_qsort, drop_array},
        {"bsearch", "log(n)", 256, landaulet_points_doubling("n", 2048, 131072), {0}, NULL, 0,
         build_sorted_array, NULL, NULL, fresh_present_key, work_bsearch, drop_array},
        {"memcpy", "n", 16, landaulet_points_doubling("n", 2048, 131072), {0}, NULL, 0,
         build_array, NULL, NULL, NULL, work_memcpy, drop_array},
        {"memmove", "n", 16, landaulet_points_doubling("n", 2048, 131072), {0}, NULL, 0,
         build_array, NULL, NULL, NULL, work_memmove, drop_array},
        {"memchr", "n", 16, landaulet_points_doubling("n", 2048, 131072), {0}, NULL, 0,
         build_bytes, NULL, NULL, NULL, work_memchr, drop_bytes},
        {"strlen", "n", 16, landaulet_points_doubling("n", 2048, 131072), {0}, NULL, 0,
         build_bytes, NULL, NULL, NULL, work_strlen, drop_bytes},
    };
    for (size_t i = 0; i < sizeof(benches) / sizeof(benches[0]); ++i) {
        landaulet_suite_add(&suite, benches[i]);
    }

    int code = landaulet_suite_main(&suite, argc, argv);
    landaulet_suite_free(&suite);
    return code;
}
