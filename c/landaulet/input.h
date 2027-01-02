/* Showing an input to landaulet, and putting other bytes into it, for the C11 landaulet driver. */

#ifndef LANDAULET_INPUT_H
#define LANDAULET_INPUT_H

#include "protocol.h"

typedef void *landaulet_build_fn(const landaulet_sizes *sizes);
typedef void landaulet_state_fn(void *state);

/* Keeps a function as it is written: with all of its parameters, and not put into its callers. */
#if defined(__clang__)
#define LANDAULET_KEPT __attribute__((noinline))
#elif defined(__GNUC__)
#define LANDAULET_KEPT __attribute__((noipa))
#else
#define LANDAULET_KEPT
#endif

/* Landaulet stops the program here to read the input from memory. What the input is made of it finds
 * out by what the functions that are given it, or make it, take it for. */
LANDAULET_KEPT static void landaulet_input(void *input,
                                           landaulet_state_fn *work,
                                           landaulet_state_fn *fresh,
                                           landaulet_build_fn *build,
                                           landaulet_state_fn *drop) {
#if defined(__GNUC__) || defined(__clang__)
    __asm__ __volatile__("" ::"r"(input), "r"(work), "r"(fresh), "r"(build), "r"(drop) : "memory");
#else
    (void)input, (void)work, (void)fresh, (void)build, (void)drop;
#endif
}

/* What comes after a sign that has to be there. */
static inline char *landaulet_after(char *p, char sign) {
    if (*p != sign) {
        fprintf(stderr, "landaulet: expected '%c' in what to put into the input\n", sign);
        exit(1);
    }
    return p + 1;
}

static inline unsigned char landaulet_hex_digit(char digit) {
    static const char k_digits[] = "0123456789abcdef";
    const char *found = digit == '\0' ? NULL : strchr(k_digits, digit);
    if (found == NULL) {
        fprintf(stderr, "landaulet: expected two hexadecimal digits for each byte\n");
        exit(1);
    }
    return (unsigned char)(found - k_digits);
}

#define LANDAULET_MAX_STEPS 32

/* Bytes to put into the input, and how to get there: so far on from where it starts, to where what is
 * there points, so far on from there, and so forth. */
typedef struct {
    size_t steps[LANDAULET_MAX_STEPS];
    size_t step_count;
    const unsigned char *bytes;
    size_t len;
} landaulet_patch;

typedef struct {
    landaulet_patch *items;
    size_t len;
    size_t cap;
    /* Whether there is anything to put there, be it nothing. */
    bool is_given;
} landaulet_patches;

static inline char *landaulet_read_steps(char *p, landaulet_patch *patch) {
    while (*p != ']') {
        p = patch->step_count == 0 ? p : landaulet_after(p, ',');
        char *end = NULL;
        size_t step = (size_t)strtoull(p, &end, 10);
        if (end == p || patch->step_count == LANDAULET_MAX_STEPS) {
            fprintf(stderr, "landaulet: no way to where to put something into the input\n");
            exit(1);
        }
        patch->steps[patch->step_count++] = step;
        p = end;
    }
    return p + 1;
}

/* Turns the digits into the bytes that they stand for, where they are. */
static inline char *landaulet_read_bytes(char *p, landaulet_patch *patch) {
    unsigned char *to = (unsigned char *)p;
    patch->bytes = to;
    for (; *p != '"'; p += 2) {
        unsigned char high = landaulet_hex_digit(p[0]);
        *to++ = (unsigned char)(high << 4 | landaulet_hex_digit(p[1]));
    }
    patch->len = (size_t)(to - patch->bytes);
    return p + 1;
}

/* Reads `[[[8,0],"00ff"],...]`. What is read goes on being part of the text. */
static inline landaulet_patches landaulet_read_patches(char *text) {
    landaulet_patches all = {NULL, 0, 0, true};
    char *p = landaulet_after(text, '[');
    while (*p != ']') {
        landaulet_patch patch = {{0}, 0, NULL, 0};
        p = landaulet_read_steps(landaulet_after(landaulet_after(p, '['), '['), &patch);
        p = landaulet_read_bytes(landaulet_after(landaulet_after(p, ','), '"'), &patch);
        p = landaulet_after(p, ']');
        p += *p == ',' ? 1 : 0;
        if (all.len == all.cap) {
            all.items =
                (landaulet_patch *)landaulet_grow(all.items, &all.cap, sizeof(landaulet_patch));
        }
        all.items[all.len++] = patch;
    }
    return all;
}

static inline void landaulet_put(void *input, const landaulet_patches *patches) {
    for (size_t i = 0; i < patches->len; ++i) {
        const landaulet_patch *patch = &patches->items[i];
        unsigned char *at = (unsigned char *)input;
        for (size_t step = 0; step < patch->step_count; ++step) {
            if (step > 0) {
                memcpy((void *)&at, at, sizeof(unsigned char *));
            }
            at += patch->steps[step];
        }
        memcpy(at, patch->bytes, patch->len);
    }
}

/* Has the allocator tidy up what was freed while the runs were read. It leaves that until something
 * large is asked for, which may be in the function measured. */
static inline void landaulet_tidy_up(void) {
    void *volatile large = malloc((size_t)1 << 16);
    free(large);
}

#endif /* LANDAULET_INPUT_H */
