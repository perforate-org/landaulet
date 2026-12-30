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

int main(void) {
    test_points_doubling_and_product();
    test_describe_run_and_batch();
    puts("c driver tests passed");
    return 0;
}
