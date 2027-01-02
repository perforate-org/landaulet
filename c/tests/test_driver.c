#include "landaulet.h"

#include <assert.h>
#include <stdio.h>
#include <string.h>

typedef struct {
    size_t n;
    size_t *fresh_calls;
    size_t *work_calls;
} demo_state;

static size_t g_fresh_calls = 0;
static size_t g_work_calls = 0;

static void *demo_build(const landaulet_sizes *sizes) {
    demo_state *st = (demo_state *)malloc(sizeof(demo_state));
    st->n = landaulet_size_count(sizes, "n");
    st->fresh_calls = &g_fresh_calls;
    st->work_calls = &g_work_calls;
    return st;
}

static void demo_fresh(void *ptr) {
    demo_state *st = (demo_state *)ptr;
    (*st->fresh_calls)++;
}

static void demo_work(void *ptr) {
    demo_state *st = (demo_state *)ptr;
    *st->work_calls += st->n;
    landaulet_record("message_bytes", (uint64_t)st->n * 4);
    LANDAULET_BLACK_BOX(*st->work_calls);
}

static void demo_drop(void *ptr) {
    free(ptr);
}

static void test_points_doubling_and_product(void) {
    landaulet_points xs = landaulet_points_doubling("n", 4, 16);
    assert(xs.len == 3);
    assert(landaulet_size_count(&xs.items[0], "n") == 4);
    assert(landaulet_size_count(&xs.items[2], "n") == 16);

    landaulet_points ys = landaulet_points_doubling("m", 2, 4);
    landaulet_points grid = landaulet_points_product(&xs, &ys);
    assert(grid.len == 6);
    assert(landaulet_size_count(&grid.items[0], "n") == 4);
    assert(landaulet_size_count(&grid.items[0], "m") == 2);
    assert(landaulet_size_count(&grid.items[5], "n") == 16);
    assert(landaulet_size_count(&grid.items[5], "m") == 4);

    landaulet_points_free(&xs);
    landaulet_points_free(&ys);
    landaulet_points_free(&grid);
}

static void test_describe_run_and_batch(void) {
    g_fresh_calls = 0;
    g_work_calls = 0;

    landaulet_suite suite;
    landaulet_suite_init(&suite);
    landaulet_bench bench = {0};
    bench.name = "demo";
    bench.cost = "n";
    bench.rounds = 4;
    bench.points = landaulet_points_doubling("n", 8, 16);
    bench.build = demo_build;
    bench.fresh = demo_fresh;
    bench.work = demo_work;
    bench.drop = demo_drop;
    landaulet_suite_add(&suite, bench);

    FILE *out = tmpfile();
    assert(out != NULL);
    const char *describe_argv[] = {"describe"};
    assert(landaulet_suite_answer(&suite, 1, describe_argv, out, stdin) == 0);
    rewind(out);
    char buf[1024] = {0};
    size_t read = fread(buf, 1, sizeof(buf) - 1, out);
    assert(read > 0);
    assert(strstr(buf, "\"language\":\"c\"") != NULL);
    assert(strstr(buf, "\"name\":\"demo\"") != NULL);
    assert(strstr(buf, "\"cost\":\"n\"") != NULL);
    assert(strstr(buf, "\"batch_marker\":\"*landaulet_batch_boundary*\"") != NULL);
    assert(strstr(buf, "\"input_marker\":\"landaulet_input\"") != NULL);
    assert(strstr(buf, "\"counter\":\"driver\"") != NULL);
    fclose(out);

    const char *fresh_argv[] = {"run", "demo", "average", "fresh", "3", "n=8"};
    assert(landaulet_suite_answer(&suite, 6, fresh_argv, stdout, stdin) == 0);
    assert(g_fresh_calls == 3);
    assert(g_work_calls == 0);

    const char *work_argv[] = {"run", "demo", "average", "work", "2", "n=16"};
    assert(landaulet_suite_answer(&suite, 6, work_argv, stdout, stdin) == 0);
    assert(g_fresh_calls == 5);
    assert(g_work_calls == 32);

    FILE *count_out = tmpfile();
    assert(count_out != NULL);
    const char *count_argv[] = {"count", "demo", "average", "work", "3", "n=8"};
    assert(landaulet_suite_answer(&suite, 6, count_argv, count_out, stdin) == 0);
    rewind(count_out);
    char count_buf[256] = {0};
    assert(fread(count_buf, 1, sizeof(count_buf) - 1, count_out) > 0);
    assert(strcmp(count_buf, "{\"instructions\":3,\"metrics\":{\"message_bytes\":96}}\n") == 0);
    fclose(count_out);

    FILE *batch_in = tmpfile();
    assert(batch_in != NULL);
    fputs("[\"run\",\"demo\",\"average\",\"fresh\",\"2\",\"n=8\"]\n", batch_in);
    fputs("[\"run\",\"demo\",\"average\",\"work\",\"3\",\"n=8\"]\n", batch_in);
    rewind(batch_in);
    const char *batch_argv[] = {"batch"};
    assert(landaulet_suite_answer(&suite, 1, batch_argv, stdout, batch_in) == 0);
    fclose(batch_in);
    assert(g_fresh_calls == 13);
    assert(g_work_calls == 80);

    landaulet_suite_free(&suite);
}

static uint64_t fibonacci(uint64_t n) {
    LANDAULET_STATE(n);
    return n < 2 ? n : fibonacci(n - 1) + fibonacci(n - 2);
}

static size_t rods(size_t length, size_t *kept) {
    LANDAULET_STATE((int64_t)length);
    if (kept[length] == 0) {
        size_t found = 1;
        for (size_t rest = 0; rest < length; ++rest) {
            found += rods(rest, kept);
        }
        kept[length] = found;
    }
    return kept[length];
}

static void rods_work(void *ptr) {
    size_t kept[7] = {0};
    LANDAULET_BLACK_BOX(rods(((demo_state *)ptr)->n, kept));
}

static void ready_state(void *ptr) {
    (void)ptr;
    LANDAULET_STATE(-1, -1);
}

static void fibonacci_work(void *ptr) {
    LANDAULET_BLACK_BOX(fibonacci(((demo_state *)ptr)->n));
}

static void expect_metrics(const landaulet_suite *suite, const char **argv, const char *expected) {
    FILE *out = tmpfile();
    assert(out != NULL);
    assert(landaulet_suite_answer(suite, 6, argv, out, stdin) == 0);
    rewind(out);
    char buf[256] = {0};
    assert(fread(buf, 1, sizeof(buf) - 1, out) > 0);
    assert(strstr(buf, expected) != NULL);
    fclose(out);
}

static void count_states(const landaulet_suite *suite, const char *part, const char *expected) {
    const char *argv[] = {"count", "fibonacci", "average", part, "2", "n=5"};
    expect_metrics(suite, argv, expected);
}

static void test_states_are_counted_for_each_call_by_itself(void) {
    landaulet_suite suite;
    landaulet_suite_init(&suite);
    landaulet_bench bench = {0};
    bench.name = "fibonacci";
    bench.cost = "1, states: n";
    bench.points = landaulet_points_doubling("n", 5, 5);
    bench.build = demo_build;
    bench.fresh = ready_state;
    bench.work = fibonacci_work;
    bench.drop = demo_drop;
    landaulet_suite_add(&suite, bench);
    count_states(&suite, "work", "{\"calls\":32,\"states\":14,\"solved\":32}");
    count_states(&suite, "fresh", "{\"calls\":2,\"states\":2,\"solved\":2}");
    landaulet_suite_free(&suite);
}

static void test_a_result_looked_up_is_not_solved_again(void) {
    landaulet_suite suite;
    landaulet_suite_init(&suite);
    landaulet_bench bench = {0};
    bench.name = "rods";
    bench.cost = "1";
    bench.points = landaulet_points_doubling("n", 6, 6);
    bench.build = demo_build;
    bench.work = rods_work;
    bench.drop = demo_drop;
    landaulet_suite_add(&suite, bench);
    const char *argv[] = {"count", "rods", "average", "work", "2", "n=6"};
    /* Length 0 asks for none, and is solved each of the 6 times; the 6 others once. */
    expect_metrics(&suite, argv, "{\"calls\":44,\"states\":14,\"solved\":24}");
    landaulet_suite_free(&suite);
}

static void test_many_states_are_told_apart(void) {
    landaulet_state_set set = {NULL, 0, 0};
    for (int round = 0; round < 2; ++round) {
        for (int64_t i = 0; i < 1000; ++i) {
            const int64_t key[] = {i % 10, i / 10};
            size_t known = set.len;
            landaulet_state_known(&set, key, sizeof(key));
            assert(set.len - known == (round == 0 ? 1 : 0));
        }
    }
    const int64_t shorter[] = {0};
    landaulet_state_known(&set, shorter, sizeof(shorter));
    assert(set.len == 1001);
    for (size_t i = 0; i < set.cap; ++i) {
        free(set.slots[i].state);
    }
    free(set.slots);
}

/* Goes through a binary tree of which only the sixth leaf is a result. */
static void search(uint64_t depth, uint64_t at) {
    landaulet_node_enter();
    if (depth > 0) {
        search(depth - 1, 2 * at);
        search(depth - 1, 2 * at + 1);
    } else if (at == 5) {
        landaulet_useful();
    }
    landaulet_node_leave();
}

static void search_work(void *ptr) {
    search(((demo_state *)ptr)->n, 0);
    /* Without its end: the next call must not take it for its own. */
    landaulet_node_enter();
}

static void test_nodes_on_the_way_to_a_result_are_live(void) {
    landaulet_suite suite;
    landaulet_suite_init(&suite);
    landaulet_bench bench = {0};
    bench.name = "search";
    bench.cost = "1, nodes: 2^n";
    bench.points = landaulet_points_doubling("n", 3, 3);
    bench.build = demo_build;
    bench.work = search_work;
    bench.drop = demo_drop;
    landaulet_suite_add(&suite, bench);
    const char *argv[] = {"count", "search", "average", "work", "2", "n=3"};
    expect_metrics(&suite, argv, "{\"nodes\":32,\"live\":8}");
    landaulet_suite_free(&suite);
}

typedef struct {
    size_t n;
    uint16_t *values;
} shorts;

static uint64_t g_seen = 0;

static void *build_shorts(const landaulet_sizes *sizes) {
    shorts *of = (shorts *)malloc(sizeof(shorts));
    of->n = landaulet_size_count(sizes, "n");
    of->values = (uint16_t *)calloc(of->n, sizeof(uint16_t));
    return of;
}

static void see_shorts(void *ptr) {
    const shorts *of = (const shorts *)ptr;
    for (size_t at = 0; at < of->n; ++at) {
        g_seen = g_seen * 10 + of->values[at];
    }
}

static void drop_shorts(void *ptr) {
    shorts *of = (shorts *)ptr;
    free(of->values);
    free(of);
}

static void test_other_bytes_are_put_into_the_input(void) {
    landaulet_suite suite;
    landaulet_suite_init(&suite);
    landaulet_suite_add(&suite, (landaulet_bench){.name = "see",
                                                  .cost = "n",
                                                  .points = landaulet_points_doubling("n", 3, 3),
                                                  .build = build_shorts,
                                                  .work = see_shorts,
                                                  .drop = drop_shorts});
    const char *argv[] = {"run", "see", "average", "work", "1", "n=3", "with",
                          "[[[8,0],\"01000200\"],[[8,4],\"0300\"]]"};
    g_seen = 0;
    assert(landaulet_suite_answer(&suite, 8, argv, stdout, stdin) == 0);
    assert(g_seen == 123);

    FILE *batch_in = tmpfile();
    assert(batch_in != NULL);
    const char *head = "[\"run\",\"see\",\"average\",\"work\",\"1\"";
    /* One that is longer than what is read at once, and one without anything else to put there. */
    fprintf(batch_in, "%s,\"n=3000\",\"with\",\"[[[8,0],\\\"", head);
    for (int at = 0; at < 2999; ++at) {
        fputs("0000", batch_in);
    }
    fprintf(batch_in, "0700\\\"]]\"]\n%s,\"n=3\",\"with\",\"[]\"]\n", head);
    fprintf(batch_in, "%s,\"n=3\",\"with\",\"[[[8,2],\\\"0400\\\"]]\"]", head);
    rewind(batch_in);
    const char *batch_argv[] = {"batch"};
    g_seen = 0;
    assert(landaulet_suite_answer(&suite, 1, batch_argv, stdout, batch_in) == 0);
    assert(g_seen == 7000040);
    fclose(batch_in);
    landaulet_suite_free(&suite);
}

int main(void) {
    test_other_bytes_are_put_into_the_input();
    test_nodes_on_the_way_to_a_result_are_live();
    test_states_are_counted_for_each_call_by_itself();
    test_a_result_looked_up_is_not_solved_again();
    test_many_states_are_told_apart();
    test_points_doubling_and_product();
    test_describe_run_and_batch();
    puts("c driver tests passed");
    return 0;
}
