/* What the few files taken from libgit2 need of the rest of it. */

#pragma once

#include <assert.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#define GIT_INLINE(type) static inline type
#define GIT_UNUSED(x) ((void)(x))
#define GITERR_CHECK_ALLOC(p)                                                                      \
    if (!(p))                                                                                      \
    return -1
#define git__malloc malloc
#define git__free free
#define git__realloc realloc
#define git__reallocarray reallocarray

static inline int git__tolower(int letter) {
    return letter >= 'A' && letter <= 'Z' ? letter - 'A' + 'a' : letter;
}

typedef int (*git__tsort_cmp)(const void *a, const void *b);
typedef int (*git__sort_r_cmp)(const void *a, const void *b, void *payload);
extern void git__tsort(void **dst, size_t size, git__tsort_cmp cmp);
extern void git__tsort_r(void **dst, size_t size, git__sort_r_cmp cmp, void *payload);
