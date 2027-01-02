/* More functions that are given a secret, written once landaulet was right about all in `secrets.c`. What
 * it made of them the first time is in `crates/cli/tests/secrets.md`.
 *
 *     gcc -std=c11 -O2 -g -Ic c/examples/secrets_more.c -o /tmp/secrets_more -lm
 *     landaulet measure -- /tmp/secrets_more
 */

#include "landaulet.h"

#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

/* Landaulet looks at what the function is given, so that the compiler is not to put it into its callers. */
#define APART __attribute__((noinline))

/* Keeps the compiler from finding out what a number may be, and so from making a branch of it. */
static uint32_t hidden(uint32_t value) {
    __asm__("" : "+r"(value));
    return value;
}

static void fill(void *into, size_t count, uint8_t seed) {
    for (size_t at = 0; at < count; ++at) {
        ((uint8_t *)into)[at] = seed;
        seed = (uint8_t)(seed * 141 + 59);
    }
}

/* ---- Keys within a structure of a fixed size. ---- */

typedef struct {
    uint8_t tag[16];
    uint8_t expected[16];
    uint32_t key[4];
    uint32_t data[4];
} message;

APART static bool is_genuine(const message *of) {
    for (size_t at = 0; at < sizeof of->tag; ++at) {
        if (of->tag[at] != of->expected[at]) {
            return false;
        }
    }
    return true;
}

/* A cipher of sums, turns and differences, as TEA. */
APART static uint32_t scrambled(const message *of) {
    uint32_t left = of->data[0];
    uint32_t right = of->data[1];
    uint32_t sum = 0;
    for (int turn = 0; turn < 16; ++turn) {
        sum += 0x9e3779b9;
        left += ((right << 4) + of->key[0]) ^ (right + sum) ^ ((right >> 5) + of->key[1]);
        right += ((left << 4) + of->key[2]) ^ (left + sum) ^ ((left >> 5) + of->key[3]);
    }
    return left ^ right;
}

/* Only one key in many goes another way. */
APART static uint32_t with_weak_key(const message *of) {
    if (of->key[2] == 0x5ca1ab1e) {
        return scrambled(of);
    }
    return of->key[0] ^ of->data[0];
}

/* ---- Texts that end with a zero. ---- */

typedef struct {
    char *password;
    char *typed;
} login;

APART static bool may_enter(const char *password, const char *typed) {
    return strcmp(password, typed) == 0;
}

APART static uint32_t checksum(const char *password) {
    uint32_t sum = 5381;
    for (; *password != '\0'; ++password) {
        sum = sum * 33 + (uint8_t)*password;
    }
    return sum;
}

/* ---- Numbers of many limbs. ---- */

typedef struct {
    size_t limbs;
    uint64_t *a;
    uint64_t *b;
    uint64_t *sum;
} big;

APART static bool is_less(const uint64_t *a, const uint64_t *b, size_t limbs) {
    while (limbs-- > 0) {
        if (a[limbs] != b[limbs]) {
            return a[limbs] < b[limbs];
        }
    }
    return false;
}

APART static void add(uint64_t *sum, const uint64_t *a, const uint64_t *b, size_t limbs) {
    unsigned __int128 carry = 0;
    for (size_t at = 0; at < limbs; ++at) {
        carry += (unsigned __int128)a[at] + b[at];
        sum[at] = (uint64_t)carry;
        carry >>= 64;
    }
}

APART static size_t bits_set(const uint64_t *a, size_t limbs) {
    size_t count = 0;
    for (size_t at = 0; at < limbs; ++at) {
        for (uint64_t rest = a[at]; rest != 0; rest &= rest - 1) {
            ++count;
        }
    }
    return count;
}

/* ---- Lists of nodes. ---- */

typedef struct node {
    uint32_t value;
    struct node *next;
} node;

typedef struct {
    node *first;
    uint32_t sought;
} list;

APART static bool is_in(const node *first, uint32_t sought) {
    for (; first != NULL; first = first->next) {
        if (first->value == sought) {
            return true;
        }
    }
    return false;
}

APART static uint32_t sum_of(const node *first) {
    uint32_t sum = 0;
    for (; first != NULL; first = first->next) {
        sum += first->value;
    }
    return sum;
}

/* ---- Bytes behind a length. ---- */

typedef struct {
    size_t length;
    uint8_t *bytes;
    char *text;
} blob;

APART static void hexadecimal(const uint8_t *bytes, size_t length, char *text) {
    static const char digits[] = "0123456789abcdef";
    for (size_t at = 0; at < length; ++at) {
        text[2 * at] = digits[bytes[at] >> 4];
        text[2 * at + 1] = digits[bytes[at] & 15];
    }
}

APART static void hexadecimal_by_sums(const uint8_t *bytes, size_t length, char *text) {
    for (size_t at = 0; at < 2 * length; ++at) {
        const uint32_t digit = hidden((bytes[at / 2] >> (at % 2 == 0 ? 4 : 0)) & 15U);
        text[at] = (char)('0' + digit + (((9 - digit) >> 31) & ('a' - '0' - 10U)));
    }
}

/* How many bytes are left without the padding, whose bytes each say how long it is. */
APART static size_t unpadded(const uint8_t *bytes, size_t length) {
    const size_t padding = bytes[length - 1];
    if (padding == 0 || padding > length) {
        return 0;
    }
    for (size_t at = 1; at <= padding; ++at) {
        if (bytes[length - at] != padding) {
            return 0;
        }
    }
    return length - padding;
}

/* Puts four numbers at a time in order, without a branch. */
APART static void in_order(uint8_t *bytes, size_t length) {
    for (size_t from = 0; from + 4 <= length; from += 4) {
        static const uint8_t pairs[5][2] = {{0, 1}, {2, 3}, {0, 2}, {1, 3}, {1, 2}};
        for (size_t at = 0; at < 5; ++at) {
            uint8_t *const a = &bytes[from + pairs[at][0]];
            uint8_t *const b = &bytes[from + pairs[at][1]];
            const uint32_t is_more = hidden(((uint32_t)*b - *a) >> 31);
            const uint8_t change = (uint8_t)((*a ^ *b) & (0U - is_more));
            *a ^= change;
            *b ^= change;
        }
    }
}

/* ---- What it is measured on. ---- */

static void *build_message(const landaulet_sizes *sizes) {
    (void)sizes;
    message *of = (message *)malloc(sizeof(message));
    fill(of, sizeof(message), 9);
    return of;
}

static void *build_login(const landaulet_sizes *sizes) {
    const size_t n = landaulet_size_count(sizes, "n");
    login *of = (login *)malloc(sizeof(login));
    of->password = (char *)calloc(n + 1, 1);
    of->typed = (char *)calloc(n + 1, 1);
    memset(of->password, 'p', n);
    memset(of->typed, 'q', n);
    return of;
}

static void drop_login(void *input) {
    login *of = (login *)input;
    free(of->password);
    free(of->typed);
    free(of);
}

static void *build_big(const landaulet_sizes *sizes) {
    big *of = (big *)malloc(sizeof(big));
    of->limbs = landaulet_size_count(sizes, "n");
    of->a = (uint64_t *)malloc(of->limbs * sizeof(uint64_t));
    of->b = (uint64_t *)malloc(of->limbs * sizeof(uint64_t));
    of->sum = (uint64_t *)calloc(of->limbs, sizeof(uint64_t));
    fill(of->a, of->limbs * sizeof(uint64_t), 3);
    fill(of->b, of->limbs * sizeof(uint64_t), 4);
    return of;
}

static void drop_big(void *input) {
    big *of = (big *)input;
    free(of->a);
    free(of->b);
    free(of->sum);
    free(of);
}

static void *build_list(const landaulet_sizes *sizes) {
    list *of = (list *)malloc(sizeof(list));
    of->first = NULL;
    for (size_t at = 0; at < landaulet_size_count(sizes, "n"); ++at) {
        node *const first = (node *)malloc(sizeof(node));
        *first = (node){.value = (uint32_t)(at * 7919 % 1009), .next = of->first};
        of->first = first;
    }
    of->sought = 5000;
    return of;
}

static void drop_list(void *input) {
    list *of = (list *)input;
    while (of->first != NULL) {
        node *const next = of->first->next;
        free(of->first);
        of->first = next;
    }
    free(of);
}

static void *build_blob(const landaulet_sizes *sizes) {
    blob *of = (blob *)malloc(sizeof(blob));
    of->length = landaulet_size_count(sizes, "n");
    of->bytes = (uint8_t *)malloc(of->length);
    of->text = (char *)calloc(2, of->length);
    fill(of->bytes, of->length, 5);
    of->bytes[of->length - 1] = 2;
    of->bytes[of->length - 2] = 2;
    return of;
}

static void drop_blob(void *input) {
    blob *of = (blob *)input;
    free(of->bytes);
    free(of->text);
    free(of);
}

static void work_is_genuine(void *input) { LANDAULET_BLACK_BOX(is_genuine((message *)input)); }
static void work_scrambled(void *input) { LANDAULET_BLACK_BOX(scrambled((message *)input)); }
static void work_with_weak_key(void *input) {
    LANDAULET_BLACK_BOX(with_weak_key((message *)input));
}
static void work_may_enter(void *input) {
    const login *of = (const login *)input;
    LANDAULET_BLACK_BOX(may_enter(of->password, of->typed));
}
static void work_checksum(void *input) {
    LANDAULET_BLACK_BOX(checksum(((const login *)input)->password));
}
static void work_is_less(void *input) {
    const big *of = (const big *)input;
    LANDAULET_BLACK_BOX(is_less(of->a, of->b, of->limbs));
}
static void work_add(void *input) {
    const big *of = (const big *)input;
    add(of->sum, of->a, of->b, of->limbs);
}
static void work_bits_set(void *input) {
    const big *of = (const big *)input;
    LANDAULET_BLACK_BOX(bits_set(of->a, of->limbs));
}
static void work_is_in(void *input) {
    const list *of = (const list *)input;
    LANDAULET_BLACK_BOX(is_in(of->first, of->sought));
}
static void work_sum_of(void *input) {
    LANDAULET_BLACK_BOX(sum_of(((const list *)input)->first));
}
static void work_hexadecimal(void *input) {
    const blob *of = (const blob *)input;
    hexadecimal(of->bytes, of->length, of->text);
}
static void work_hexadecimal_by_sums(void *input) {
    const blob *of = (const blob *)input;
    hexadecimal_by_sums(of->bytes, of->length, of->text);
}
static void work_unpadded(void *input) {
    const blob *of = (const blob *)input;
    LANDAULET_BLACK_BOX(unpadded(of->bytes, of->length));
}
static void work_in_order(void *input) {
    const blob *of = (const blob *)input;
    in_order(of->bytes, of->length);
}

static landaulet_bench bench(const char *name, const char *cost, landaulet_build_fn *build,
                             landaulet_state_fn *work, landaulet_state_fn *drop) {
    return (landaulet_bench){
        .name = name,
        .cost = cost,
        .points = landaulet_points_doubling("n", 8, 64),
        .build = build,
        .work = work,
        .drop = drop,
    };
}

int main(int argc, char **argv) {
    static const char k_password[] = "n, constant_time: password";
    static const char k_bytes[] = "n, constant_time: bytes";
    const landaulet_bench benches[] = {
        bench("is_genuine", "1, constant_time: tag", build_message, work_is_genuine, free),
        bench("scrambled", "1, constant_time: key", build_message, work_scrambled, free),
        bench("with_weak_key", "1, constant_time: key", build_message, work_with_weak_key, free),
        bench("may_enter", k_password, build_login, work_may_enter, drop_login),
        bench("checksum", k_password, build_login, work_checksum, drop_login),
        bench("is_less", "n, constant_time: a", build_big, work_is_less, drop_big),
        bench("add", "n, constant_time: a", build_big, work_add, drop_big),
        bench("bits_set", "n, constant_time: a", build_big, work_bits_set, drop_big),
        bench("is_in", "n, constant_time: sought", build_list, work_is_in, drop_list),
        bench("sum_of", "n, constant_time: value", build_list, work_sum_of, drop_list),
        bench("hexadecimal", k_bytes, build_blob, work_hexadecimal, drop_blob),
        bench("hexadecimal_by_sums", k_bytes, build_blob, work_hexadecimal_by_sums, drop_blob),
        bench("unpadded", k_bytes, build_blob, work_unpadded, drop_blob),
        bench("in_order", k_bytes, build_blob, work_in_order, drop_blob),
    };
    landaulet_suite suite;
    landaulet_suite_init(&suite);
    for (size_t at = 0; at < sizeof(benches) / sizeof(benches[0]); ++at) {
        landaulet_suite_add(&suite, benches[at]);
    }
    int code = landaulet_suite_main(&suite, argc, argv);
    landaulet_suite_free(&suite);
    return code;
}
