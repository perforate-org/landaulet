/* libgit2 0.24: matching a path with a pattern by the `fnmatch` of BSD, which took exponentially
 * long and was replaced in 0.99; and sorting. */

#include "globs.h"

#include "util.h"

#include "fnmatch.h"

static void match(void *input) {
    globs *of = (globs *)input;
    LANDAULET_BLACK_BOX(p_fnmatch(of->pattern, of->text, 0));
}

static int compare(const void *a, const void *b) {
    const intptr_t one = (intptr_t)a;
    const intptr_t other = (intptr_t)b;
    return (one > other) - (one < other);
}

static void sort(void *input) {
    ints *of = (ints *)input;
    void **all = (void **)malloc(of->n * sizeof(void *));
    for (size_t at = 0; at < of->n; ++at) {
        all[at] = (void *)(intptr_t)of->given[at];
    }
    git__tsort(all, of->n, compare);
    LANDAULET_BLACK_BOX(all[0]);
    free(all);
}

int main(int argc, char **argv) {
    const landaulet_bench benches[] = {
        glob_bench("p_fnmatch", match),
        search_bench("git__tsort", "n * log(n)", build_ints, sort, drop_ints),
    };
    return ANSWER(benches);
}
