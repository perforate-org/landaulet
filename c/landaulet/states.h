/* The states that a function got to during one measured call, for the C11 landaulet driver. */

#ifndef LANDAULET_STATES_H
#define LANDAULET_STATES_H

#include "metrics.h"

typedef struct {
    uint64_t hash;
    size_t size;
    void *key; /* NULL where the slot is free. */
} landaulet_state_slot;

/* An open-addressing hash set of keys, compared byte by byte. */
typedef struct {
    landaulet_state_slot *slots;
    size_t cap; /* 0 or a power of two. */
    size_t len;
} landaulet_state_set;

static inline landaulet_state_set *landaulet_states(void) {
    static landaulet_state_set states = {NULL, 0, 0};
    return &states;
}

/* Starts the next call without any states. */
static inline void landaulet_forget_states(void) {
    landaulet_state_set *set = landaulet_states();
    for (size_t i = 0; i < set->cap; ++i) {
        free(set->slots[i].key);
    }
    free(set->slots);
    set->slots = NULL;
    set->cap = 0;
    set->len = 0;
}

static inline void *landaulet_allocated(void *ptr) {
    if (ptr == NULL) {
        fprintf(stderr, "landaulet: out of memory\n");
        exit(1);
    }
    return ptr;
}

/* FNV-1a. */
static inline uint64_t landaulet_hash(const void *key, size_t size) {
    const unsigned char *bytes = (const unsigned char *)key;
    uint64_t hash = UINT64_C(14695981039346656037);
    for (size_t i = 0; i < size; ++i) {
        hash = (hash ^ bytes[i]) * UINT64_C(1099511628211);
    }
    return hash;
}

/* The slot that holds the key, or the free one where it belongs. */
static inline landaulet_state_slot *landaulet_state_find(const landaulet_state_set *set,
                                                         uint64_t hash,
                                                         const void *key,
                                                         size_t size) {
    size_t at = (size_t)(hash ^ (hash >> 32)) & (set->cap - 1);
    for (;;) {
        landaulet_state_slot *slot = &set->slots[at];
        if (slot->key == NULL ||
            (slot->hash == hash && slot->size == size && memcmp(slot->key, key, size) == 0)) {
            return slot;
        }
        at = (at + 1) & (set->cap - 1);
    }
}

static inline void landaulet_state_grow(landaulet_state_set *set) {
    landaulet_state_set grown = {NULL, set->cap == 0 ? 64 : set->cap * 2, set->len};
    grown.slots = (landaulet_state_slot *)landaulet_allocated(
        calloc(grown.cap, sizeof(landaulet_state_slot)));
    for (size_t i = 0; i < set->cap; ++i) {
        landaulet_state_slot slot = set->slots[i];
        if (slot.key != NULL) {
            *landaulet_state_find(&grown, slot.hash, slot.key, slot.size) = slot;
        }
    }
    free(set->slots);
    *set = grown;
}

/* Whether the key was not there yet. */
static inline bool landaulet_state_insert(landaulet_state_set *set, const void *key, size_t size) {
    if (set->len >= set->cap / 2) {
        landaulet_state_grow(set);
    }
    uint64_t hash = landaulet_hash(key, size);
    landaulet_state_slot *slot = landaulet_state_find(set, hash, key, size);
    if (slot->key != NULL) {
        return false;
    }
    slot->key = landaulet_allocated(malloc(size > 0 ? size : 1));
    memcpy(slot->key, key, size);
    slot->hash = hash;
    slot->size = size;
    set->len++;
    return true;
}

/* Says that the function got to a state of the problem it solves: what a call of a recursion is
 * given. The key is compared byte by byte, so a struct with padding has to be zeroed first;
 * LANDAULET_STATE takes integers instead.
 *
 * `landaulet measure --backend driver` sets how often that happens (`calls`) against how many
 * different states there are (`states`), and says so where the same is solved again and again. Say
 * it first thing in the call, before a result kept is looked up. Leave out of the key what does
 * not change the result. Each call that is measured starts without any states. */
static inline void landaulet_state(const void *key, size_t size) {
    if (!landaulet_is_counting()) {
        return;
    }
    landaulet_record("calls", 1);
    if (landaulet_state_insert(landaulet_states(), key, size)) {
        landaulet_record("states", 1);
    }
}

/* `LANDAULET_STATE(i, j)`: a state named by integers. */
#ifdef LANDAULET_GHOST
#define LANDAULET_STATE(...) ((void)0)
#else
#define LANDAULET_STATE(...)                                       \
    do {                                                           \
        if (landaulet_is_counting()) {                             \
            const int64_t landaulet_key_[] = {__VA_ARGS__};        \
            landaulet_state(landaulet_key_, sizeof(landaulet_key_)); \
        }                                                          \
    } while (0)
#endif

#endif /* LANDAULET_STATES_H */
