/* klib, as in htslib: its sorts, and its table, in which numbers are their own hash. */

#include "search.h"

#include "htslib/khash.h"
#include "htslib/ksort.h"

double hts_drand48(void) { return 0.5; }

KSORT_INIT_GENERIC(int)
KHASH_SET_INIT_INT(numbers)

static void introsort(void *input) {
    ints *of = (ints *)input;
    ks_introsort_int(of->n, copied(of));
}

static void combsort(void *input) {
    ints *of = (ints *)input;
    ks_combsort_int(of->n, copied(of));
}

static void mergesort_(void *input) {
    ints *of = (ints *)input;
    ks_mergesort_int(of->n, copied(of), NULL);
}

static void ksmall(void *input) {
    ints *of = (ints *)input;
    LANDAULET_BLACK_BOX(ks_ksmall_int(of->n, copied(of), of->n / 2));
}

static void put(void *input) {
    ints *of = (ints *)input;
    khash_t(numbers) *all = kh_init(numbers);
    for (size_t at = 0; at < of->n; ++at) {
        int is_new = 0;
        kh_put(numbers, all, (khint32_t)of->given[at], &is_new);
    }
    LANDAULET_BLACK_BOX(kh_size(all));
    kh_destroy(numbers, all);
}

int main(int argc, char **argv) {
    const landaulet_bench benches[] = {
        search_bench("ks_introsort", "n * log(n)", build_ints, introsort, drop_ints),
        search_bench("ks_combsort", "n^2", build_ints, combsort, drop_ints),
        search_bench("ks_mergesort", "n * log(n)", build_ints, mergesort_, drop_ints),
        search_bench("ks_ksmall", "n", build_ints, ksmall, drop_ints),
        search_bench("kh_put", "n", build_ints, put, drop_ints),
    };
    return ANSWER(benches);
}
