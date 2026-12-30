/* The nodes of a search, and which of them led to a result, for the C11 landaulet driver. */

#ifndef LANDAULET_SEARCH_H
#define LANDAULET_SEARCH_H

#include "metrics.h"

/* The nodes that the search is in, the innermost last: whether each led to a result yet. */
typedef struct {
    bool *is_live;
    size_t cap;
    size_t len;
} landaulet_open_nodes;

static inline landaulet_open_nodes *landaulet_nodes(void) {
    static landaulet_open_nodes nodes = {NULL, 0, 0};
    return &nodes;
}

/* Starts the next call without any open nodes. */
static inline void landaulet_forget_nodes(void) {
    landaulet_open_nodes *nodes = landaulet_nodes();
    free(nodes->is_live);
    nodes->is_live = NULL;
    nodes->cap = 0;
    nodes->len = 0;
}

/* Says that a search got to a node: first thing in the call of the recursion. Every way out of the
 * call has to say landaulet_node_leave(). Where there is a result, say landaulet_useful().
 *
 * `landaulet measure --backend driver` sets how many nodes there are (`nodes`) against how many led
 * to a result (`live`), themselves or by a node within: only the others can be pruned. */
static inline void landaulet_node_enter(void) {
    if (!landaulet_is_counting()) {
        return;
    }
    landaulet_open_nodes *nodes = landaulet_nodes();
    if (nodes->len == nodes->cap) {
        nodes->cap = nodes->cap == 0 ? 64 : nodes->cap * 2;
        nodes->is_live = (bool *)landaulet_allocated(
            realloc(nodes->is_live, nodes->cap * sizeof(bool)));
    }
    nodes->is_live[nodes->len++] = false;
    landaulet_record("nodes", 1);
    /* Told also if none does. */
    landaulet_record("live", 0);
}

/* Says that the search found a result, as a solution or a better one than before, in the innermost
 * node. */
static inline void landaulet_useful(void) {
    if (!landaulet_is_counting()) {
        return;
    }
    landaulet_open_nodes *nodes = landaulet_nodes();
    if (nodes->len > 0) {
        nodes->is_live[nodes->len - 1] = true;
    }
}

/* Says that the search leaves the innermost node. */
static inline void landaulet_node_leave(void) {
    if (!landaulet_is_counting()) {
        return;
    }
    landaulet_open_nodes *nodes = landaulet_nodes();
    if (nodes->len > 0 && nodes->is_live[--nodes->len]) {
        landaulet_record("live", 1);
        landaulet_useful();
    }
}

#endif /* LANDAULET_SEARCH_H */
