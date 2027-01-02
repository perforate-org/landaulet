/* Batch JSON array and CLI argument parser for the C11 landaulet driver. */

#ifndef LANDAULET_PARSE_H
#define LANDAULET_PARSE_H

#include "input.h"

#include <ctype.h>

#define LANDAULET_MAX_TOKENS 16

typedef struct {
    char *items[LANDAULET_MAX_TOKENS];
    size_t len;
} landaulet_tokens;

typedef struct {
    char *name;
    landaulet_case which;
    landaulet_part part;
    uint32_t rounds;
    landaulet_sizes sizes;
    char *owned_names[LANDAULET_MAX_SIZES];
    /* What to put into the input, and the text that it was read from. */
    landaulet_patches with;
    char *owned_with;
} landaulet_request;

static inline char *landaulet_strdup_n(const char *src, size_t n) {
    char *copy = (char *)malloc(n + 1);
    if (!copy) {
        fprintf(stderr, "landaulet: out of memory\n");
        exit(1);
    }
    memcpy(copy, src, n);
    copy[n] = '\0';
    return copy;
}

static inline void landaulet_tokens_free(landaulet_tokens *toks) {
    for (size_t i = 0; i < toks->len; ++i) {
        free(toks->items[i]);
    }
    toks->len = 0;
}

static inline void landaulet_request_free(landaulet_request *req) {
    free(req->name);
    free(req->with.items);
    free(req->owned_with);
    for (size_t i = 0; i < req->sizes.len; ++i) {
        free(req->owned_names[i]);
    }
}

static inline landaulet_case landaulet_parse_case(const char *tok) {
    if (strcmp(tok, "average") == 0) return LANDAULET_CASE_AVERAGE;
    if (strcmp(tok, "worst") == 0) return LANDAULET_CASE_WORST;
    if (strcmp(tok, "amortized") == 0) return LANDAULET_CASE_AMORTIZED;
    fprintf(stderr, "landaulet: unknown case: %s\n", tok);
    exit(1);
}

static inline landaulet_part landaulet_parse_part(const char *tok) {
    if (strcmp(tok, "fresh") == 0) return LANDAULET_PART_FRESH;
    if (strcmp(tok, "work") == 0) return LANDAULET_PART_WORK;
    fprintf(stderr, "landaulet: unknown part: %s\n", tok);
    exit(1);
}

static inline landaulet_request landaulet_parse_request(const char *const *args, size_t count) {
    if (count < 4) {
        fprintf(stderr, "landaulet: run requires <function> <case> <part> <rounds> [sizes...]\n");
        exit(1);
    }
    landaulet_request req;
    memset(&req, 0, sizeof(req));
    req.name = landaulet_strdup_n(args[0], strlen(args[0]));
    req.which = landaulet_parse_case(args[1]);
    req.part = landaulet_parse_part(args[2]);
    req.rounds = (uint32_t)strtoul(args[3], NULL, 10);
    if (count >= 6 && strcmp(args[count - 2], "with") == 0) {
        req.owned_with = landaulet_strdup_n(args[count - 1], strlen(args[count - 1]));
        req.with = landaulet_read_patches(req.owned_with);
        count -= 2;
    }
    for (size_t i = 4; i < count && req.sizes.len < LANDAULET_MAX_SIZES; ++i) {
        const char *eq = strchr(args[i], '=');
        if (!eq || eq == args[i] || eq[1] == '\0') {
            fprintf(stderr, "landaulet: bad size argument: %s\n", args[i]);
            exit(1);
        }
        char *key = landaulet_strdup_n(args[i], (size_t)(eq - args[i]));
        req.owned_names[req.sizes.len] = key;
        landaulet_sizes_set(&req.sizes, key, strtod(eq + 1, NULL));
    }
    return req;
}

static inline const char *landaulet_skip_ws(const char *p) {
    while (*p && isspace((unsigned char)*p)) {
        ++p;
    }
    return p;
}

static inline char landaulet_unescaped(char esc) {
    switch (esc) {
        case 'n': return '\n';
        case 'r': return '\r';
        case 't': return '\t';
        default: return esc;
    }
}

static inline char *landaulet_parse_json_str(const char **cursor) {
    const char *p = *cursor;
    if (*p != '"') {
        fprintf(stderr, "landaulet: expected '\"' in batch line\n");
        exit(1);
    }
    ++p;
    const char *start = p;
    while (*p && *p != '"') {
        p += (*p == '\\' && p[1] != '\0') ? 2 : 1;
    }
    if (*p != '"') {
        fprintf(stderr, "landaulet: unterminated string in batch line\n");
        exit(1);
    }
    char *out = landaulet_strdup_n(start, (size_t)(p - start));
    char *to = out;
    for (const char *from = start; from < p; ++from) {
        *to++ = *from == '\\' ? landaulet_unescaped(*++from) : *from;
    }
    *to = '\0';
    *cursor = p + 1;
    return out;
}

static inline landaulet_tokens landaulet_parse_batch_line(const char *line) {
    landaulet_tokens toks = {{NULL}, 0};
    const char *p = landaulet_skip_ws(line);
    if (*p != '[') {
        fprintf(stderr, "landaulet: expected '[' in batch line\n");
        exit(1);
    }
    p = landaulet_skip_ws(p + 1);
    while (*p && *p != ']' && toks.len < LANDAULET_MAX_TOKENS) {
        toks.items[toks.len++] = landaulet_parse_json_str(&p);
        p = landaulet_skip_ws(p);
        if (*p == ',') {
            p = landaulet_skip_ws(p + 1);
        }
    }
    return toks;
}

/* Reads a whole line into a text that grows with it. False at the end. */
static inline bool landaulet_read_line(FILE *in, char **line, size_t *cap) {
    size_t len = 0;
    do {
        if (*cap - len < 2) {
            *line = (char *)landaulet_grow(*line, cap, 1);
        }
        if (fgets(*line + len, (int)(*cap - len), in) == NULL) {
            return len > 0;
        }
        len += strlen(*line + len);
    } while ((*line)[len - 1] != '\n');
    return true;
}

#endif /* LANDAULET_PARSE_H */
