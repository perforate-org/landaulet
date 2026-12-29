/* Protocol types, JSON formatting, and argument parsing for the C11 landaulet driver. */

#ifndef LANDAULET_PROTOCOL_H
#define LANDAULET_PROTOCOL_H

#include <math.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define LANDAULET_MAX_SIZES 8

typedef struct {
    const char *names[LANDAULET_MAX_SIZES];
    double values[LANDAULET_MAX_SIZES];
    size_t len;
} landaulet_sizes;

typedef struct {
    landaulet_sizes *items;
    size_t len;
    size_t cap;
} landaulet_points;

typedef enum {
    LANDAULET_CASE_AVERAGE = 0,
    LANDAULET_CASE_WORST = 1,
    LANDAULET_CASE_AMORTIZED = 2
} landaulet_case;

typedef enum {
    LANDAULET_PART_FRESH = 0,
    LANDAULET_PART_WORK = 1
} landaulet_part;

static inline void landaulet_sizes_set(landaulet_sizes *s, const char *name, double value) {
    for (size_t i = 0; i < s->len; ++i) {
        if (strcmp(s->names[i], name) == 0) {
            s->values[i] = value;
            return;
        }
    }
    if (s->len < LANDAULET_MAX_SIZES) {
        s->names[s->len] = name;
        s->values[s->len] = value;
        s->len++;
    }
}

static inline double landaulet_size_get(const landaulet_sizes *s, const char *name) {
    for (size_t i = 0; i < s->len; ++i) {
        if (strcmp(s->names[i], name) == 0) {
            return s->values[i];
        }
    }
    fprintf(stderr, "landaulet: missing size: %s\n", name);
    exit(1);
}

static inline size_t landaulet_size_count(const landaulet_sizes *s, const char *name) {
    return (size_t)llround(landaulet_size_get(s, name));
}

static inline void *landaulet_grow(void *ptr, size_t *cap, size_t elem_size) {
    size_t next_cap = *cap == 0 ? 8 : *cap * 2;
    void *grown = realloc(ptr, next_cap * elem_size);
    if (!grown) {
        fprintf(stderr, "landaulet: out of memory\n");
        exit(1);
    }
    *cap = next_cap;
    return grown;
}

static inline void landaulet_points_push(landaulet_points *pts, landaulet_sizes s) {
    if (pts->len == pts->cap) {
        pts->items =
            (landaulet_sizes *)landaulet_grow(pts->items, &pts->cap, sizeof(landaulet_sizes));
    }
    pts->items[pts->len++] = s;
}

static inline landaulet_points landaulet_points_doubling(const char *name, size_t from, size_t to) {
    landaulet_points pts = {NULL, 0, 0};
    for (size_t n = from; n <= to; n *= 2) {
        landaulet_sizes s = {{NULL}, {0.0}, 0};
        landaulet_sizes_set(&s, name, (double)n);
        landaulet_points_push(&pts, s);
        if (n > to / 2) {
            break;
        }
    }
    return pts;
}

static inline landaulet_points landaulet_points_product(const landaulet_points *a,
                                                        const landaulet_points *b) {
    landaulet_points pts = {NULL, 0, 0};
    for (size_t i = 0; i < a->len; ++i) {
        for (size_t j = 0; j < b->len; ++j) {
            landaulet_sizes merged = a->items[i];
            for (size_t k = 0; k < b->items[j].len; ++k) {
                landaulet_sizes_set(&merged, b->items[j].names[k], b->items[j].values[k]);
            }
            landaulet_points_push(&pts, merged);
        }
    }
    return pts;
}

static inline void landaulet_points_free(landaulet_points *pts) {
    free(pts->items);
    pts->items = NULL;
    pts->len = 0;
    pts->cap = 0;
}

static inline void landaulet_write_json_str(FILE *out, const char *s) {
    static const char k_chars[] = {'"', '\\', '\n', '\r', '\t'};
    static const char *const k_esc[] = {"\\\"", "\\\\", "\\n", "\\r", "\\t"};
    fputc('"', out);
    for (const unsigned char *p = (const unsigned char *)s; *p; ++p) {
        bool escaped = false;
        for (size_t i = 0; i < sizeof(k_chars); ++i) {
            if (*p == (unsigned char)k_chars[i]) {
                fputs(k_esc[i], out);
                escaped = true;
                break;
            }
        }
        if (!escaped) {
            fputc((int)*p, out);
        }
    }
    fputc('"', out);
}

static inline void landaulet_write_json_num(FILE *out, double v) {
    if (isfinite(v) && floor(v) == v && fabs(v) < 1e15) {
        fprintf(out, "%lld", (long long)v);
    } else {
        fprintf(out, "%.15g", v);
    }
}

static inline void landaulet_write_sizes(FILE *out, const landaulet_sizes *s) {
    fputc('{', out);
    for (size_t i = 0; i < s->len; ++i) {
        if (i > 0) {
            fputc(',', out);
        }
        landaulet_write_json_str(out, s->names[i]);
        fputc(':', out);
        landaulet_write_json_num(out, s->values[i]);
    }
    fputc('}', out);
}

static inline void landaulet_write_points(FILE *out, const landaulet_points *pts) {
    fputc('[', out);
    for (size_t i = 0; i < pts->len; ++i) {
        if (i > 0) {
            fputc(',', out);
        }
        landaulet_write_sizes(out, &pts->items[i]);
    }
    fputc(']', out);
}

#endif /* LANDAULET_PROTOCOL_H */
