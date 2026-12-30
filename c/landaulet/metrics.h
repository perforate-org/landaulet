/* Domain metric accumulator for the C11 landaulet driver. */

#ifndef LANDAULET_METRICS_H
#define LANDAULET_METRICS_H

#include "protocol.h"

#include <inttypes.h>

#define LANDAULET_MAX_METRICS 16

static inline void *landaulet_allocated(void *ptr) {
    if (ptr == NULL) {
        fprintf(stderr, "landaulet: out of memory\n");
        exit(1);
    }
    return ptr;
}

typedef struct {
    const char *names[LANDAULET_MAX_METRICS];
    uint64_t values[LANDAULET_MAX_METRICS];
    size_t len;
} landaulet_metric_bag;

static inline landaulet_metric_bag **landaulet_active_metrics(void) {
    static landaulet_metric_bag *active = NULL;
    return &active;
}

static inline bool landaulet_is_counting(void) {
#ifdef LANDAULET_GHOST
    return false;
#else
    return *landaulet_active_metrics() != NULL;
#endif
}

/* Records a deterministic domain metric value (e.g. "message_bytes", "queries", "pages_read")
 * for the current `driver count` run. Compiled away under `-DLANDAULET_GHOST`. */
static inline void landaulet_record(const char *metric, uint64_t value) {
#ifdef LANDAULET_GHOST
    (void)metric;
    (void)value;
#else
    landaulet_metric_bag *bag = *landaulet_active_metrics();
    if (bag == NULL) {
        return;
    }
    for (size_t i = 0; i < bag->len; ++i) {
        if (strcmp(bag->names[i], metric) == 0) {
            bag->values[i] += value;
            return;
        }
    }
    if (bag->len < LANDAULET_MAX_METRICS) {
        bag->names[bag->len] = metric;
        bag->values[bag->len] = value;
        bag->len++;
    }
#endif
}

#ifdef LANDAULET_GHOST
#define LANDAULET_GHOST_CODE(stmt) ((void)0)
#define LANDAULET_RECORD(metric, value) ((void)0)
#else
#define LANDAULET_GHOST_CODE(stmt)       \
    do {                                 \
        if (landaulet_is_counting()) {   \
            stmt;                        \
        }                                \
    } while (0)
#define LANDAULET_RECORD(metric, value) \
    LANDAULET_GHOST_CODE(landaulet_record((metric), (value)))
#endif

static inline void landaulet_write_metrics_map(FILE *out, const landaulet_metric_bag *bag) {
    fputs(",\"metrics\":{", out);
    bool first = true;
    for (size_t i = 0; i < bag->len; ++i) {
        if (strcmp(bag->names[i], "instructions") == 0) {
            continue;
        }
        if (!first) {
            fputc(',', out);
        }
        first = false;
        landaulet_write_json_str(out, bag->names[i]);
        fprintf(out, ":%" PRIu64, bag->values[i]);
    }
    fputc('}', out);
}

static inline void landaulet_write_counted_json(FILE *out,
                                                uint64_t default_instructions,
                                                const landaulet_metric_bag *bag) {
    uint64_t instructions = default_instructions;
    bool has_extra = false;
    for (size_t i = 0; i < bag->len; ++i) {
        if (strcmp(bag->names[i], "instructions") == 0) {
            instructions = bag->values[i];
        } else {
            has_extra = true;
        }
    }
    fprintf(out, "{\"instructions\":%" PRIu64, instructions);
    if (has_extra) {
        landaulet_write_metrics_map(out, bag);
    }
    fputs("}\n", out);
}

#endif /* LANDAULET_METRICS_H */
