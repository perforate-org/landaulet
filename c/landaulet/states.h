/* The states that a function got to during one measured call, and how often it solved them, for the
 * C11 landaulet driver. */

#ifndef LANDAULET_STATES_H
#define LANDAULET_STATES_H

#include "metrics.h"

typedef struct {
    /* Whether it asked for another in any of its calls: one that then asks for none only looked its
     * result up. */
    bool asks;
    unsigned char key[];
} landaulet_known_state;

typedef struct {
    uint64_t hash;
    size_t size;
    landaulet_known_state *state; /* NULL where the slot is free. */
} landaulet_state_slot;

/* An open-addressing hash set of keys, compared byte by byte. */
typedef struct {
    landaulet_state_slot *slots;
    size_t cap; /* 0 or a power of two. */
    size_t len;
} landaulet_state_set;

/* A call for a state. */
typedef struct {
    landaulet_known_state *state;
    uintptr_t at; /* Where on the stack it is. What it calls is further down. */
    bool is_solved; /* Whether it is counted as one that solves the state. */
} landaulet_state_call;

/* The calls that the function is in, the innermost last. */
typedef struct {
    landaulet_state_call *calls;
    size_t cap;
    size_t len;
} landaulet_state_stack;

static inline landaulet_state_set *landaulet_states(void) {
    static landaulet_state_set states = {NULL, 0, 0};
    return &states;
}

static inline landaulet_state_stack *landaulet_state_calls(void) {
    static landaulet_state_stack stack = {NULL, 0, 0};
    return &stack;
}

/* Starts the next call without any states. */
static inline void landaulet_forget_states(void) {
    landaulet_state_set *set = landaulet_states();
    for (size_t i = 0; i < set->cap; ++i) {
        free(set->slots[i].state);
    }
    free(set->slots);
    set->slots = NULL;
    set->cap = 0;
    set->len = 0;
    landaulet_state_stack *stack = landaulet_state_calls();
    free(stack->calls);
    stack->calls = NULL;
    stack->cap = 0;
    stack->len = 0;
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
        if (slot->state == NULL || (slot->hash == hash && slot->size == size &&
                                    memcmp(slot->state->key, key, size) == 0)) {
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
        if (slot.state != NULL) {
            *landaulet_state_find(&grown, slot.hash, slot.state->key, slot.size) = slot;
        }
    }
    free(set->slots);
    *set = grown;
}

/* The state of a key, which is a new one if the key was not there yet. */
static inline landaulet_known_state *landaulet_state_known(landaulet_state_set *set,
                                                           const void *key,
                                                           size_t size) {
    if (set->len >= set->cap / 2) {
        landaulet_state_grow(set);
    }
    uint64_t hash = landaulet_hash(key, size);
    landaulet_state_slot *slot = landaulet_state_find(set, hash, key, size);
    if (slot->state != NULL) {
        return slot->state;
    }
    slot->state =
        (landaulet_known_state *)landaulet_allocated(malloc(sizeof(landaulet_known_state) + size));
    slot->state->asks = false;
    memcpy(slot->state->key, key, size);
    slot->hash = hash;
    slot->size = size;
    set->len++;
    return slot->state;
}

/* Goes into a call for a state. */
static inline void landaulet_state_enter(landaulet_known_state *state, uintptr_t at) {
    landaulet_state_stack *stack = landaulet_state_calls();
    /* The stack grows down on all that this runs on: those no higher have ended. */
    while (stack->len > 0 && stack->calls[stack->len - 1].at <= at) {
        stack->len--;
    }
    if (stack->len > 0) {
        landaulet_state_call *caller = &stack->calls[stack->len - 1];
        landaulet_record("solved", caller->is_solved ? 0 : 1);
        caller->is_solved = true;
        caller->state->asks = true;
    }
    if (stack->len == stack->cap) {
        stack->cap = stack->cap == 0 ? 64 : stack->cap * 2;
        stack->calls = (landaulet_state_call *)landaulet_allocated(
            realloc(stack->calls, stack->cap * sizeof(landaulet_state_call)));
    }
    landaulet_state_call call = {state, at, !state->asks};
    stack->calls[stack->len++] = call;
    landaulet_record("solved", call.is_solved ? 1 : 0);
}

/* Says that the function got to a state of the problem it solves: what a call of a recursion is
 * given. The key is compared byte by byte, so a struct with padding has to be zeroed first;
 * LANDAULET_STATE takes integers instead.
 *
 * `landaulet measure --backend driver` sets how often a state is solved (`solved`) against how many
 * different ones there are (`states`), and says so where the same is solved again and again. A call
 * that asks for no other state, where the same state did before, has only looked up a result kept
 * and is not one that solves it. All are counted as `calls`.
 *
 * Say it first thing in the call, before a result kept is looked up. Leave out of the key what does
 * not change the result. Each call that is measured starts without any states. */
static inline void landaulet_state(const void *key, size_t size) {
    if (!landaulet_is_counting()) {
        return;
    }
    landaulet_record("calls", 1);
    landaulet_state_set *set = landaulet_states();
    size_t known = set->len;
    landaulet_known_state *state = landaulet_state_known(set, key, size);
    landaulet_record("states", set->len - known);
    landaulet_state_enter(state, (uintptr_t)__builtin_frame_address(0));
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
