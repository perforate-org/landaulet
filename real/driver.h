/* What all drivers in C here have in common. */

#ifndef REAL_DRIVER_H
#define REAL_DRIVER_H

#include "landaulet.h"

static inline int answer(const landaulet_bench *benches, size_t count, int argc, char **argv) {
    landaulet_suite suite;
    landaulet_suite_init(&suite);
    for (size_t at = 0; at < count; ++at) {
        landaulet_suite_add(&suite, benches[at]);
    }
    int code = landaulet_suite_main(&suite, argc, argv);
    landaulet_suite_free(&suite);
    return code;
}

#define ANSWER(benches) answer(benches, sizeof(benches) / sizeof((benches)[0]), argc, argv)

#endif /* REAL_DRIVER_H */
