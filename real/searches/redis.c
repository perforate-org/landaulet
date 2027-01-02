/* Redis: matching a key with a pattern, which took exponentially long before CVE-2022-36021 was put
 * right, and the quicksort of NetBSD that it sorts with. */

#include "globs.h"

#include "pqsort.h"

int stringmatchlen(const char *pattern, int patternLen, const char *string, int stringLen,
                   int nocase);
unsigned int lzf_compress(const void *in, unsigned int in_len, void *out, unsigned int out_len);

static void match(void *input) {
    globs *of = (globs *)input;
    LANDAULET_BLACK_BOX(
        stringmatchlen(of->pattern, (int)strlen(of->pattern), of->text, (int)strlen(of->text), 0));
}

static int compare(const void *a, const void *b) {
    const int one = *(const int *)a;
    const int other = *(const int *)b;
    return (one > other) - (one < other);
}

static void sort(void *input) {
    ints *of = (ints *)input;
    pqsort(copied(of), of->n, sizeof(int), compare, 0, of->n - 1);
}

static void compress(void *input) {
    ints *of = (ints *)input;
    LANDAULET_BLACK_BOX(lzf_compress(of->given, (unsigned int)(of->n * sizeof(int)), of->room,
                                     (unsigned int)(of->n * sizeof(int) - 1)));
}

int main(int argc, char **argv) {
    const landaulet_bench benches[] = {
        glob_bench("stringmatchlen", match),
        search_bench("pqsort", "n * log(n)", build_ints, sort, drop_ints),
        search_bench("lzf_compress", "n", build_ints, compress, drop_ints),
    };
    return ANSWER(benches);
}
