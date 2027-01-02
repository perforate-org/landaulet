/* Functions that cost more than they declare on some inputs, though not on those that they are
 * measured on, and others that never do. `beaten` and `holds` say here which is which, for the test in
 * `crates/cli/tests/adversaries.rs`. Landaulet is not told.
 *
 *     gcc -std=c11 -O2 -g -Ic c/examples/adversaries.c -o /tmp/adversaries -lm
 *     landaulet measure --search -- /tmp/adversaries
 */

#include "landaulet.h"

#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

static uint64_t draw(uint64_t *state) {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    return *state >> 24;
}

/* Numbers, each time in another order. */
typedef struct {
    uint64_t *values;
    size_t n;
    uint64_t drawn;
} numbers;

static void *build_numbers(const landaulet_sizes *sizes) {
    numbers *of = (numbers *)malloc(sizeof(numbers));
    of->n = landaulet_size_count(sizes, "n");
    of->drawn = of->n * 2 + 1;
    of->values = (uint64_t *)malloc(of->n * sizeof(uint64_t));
    for (size_t at = 0; at < of->n; ++at) {
        of->values[at] = draw(&of->drawn) % (1 << 20);
    }
    return of;
}

static void shuffle(void *input) {
    numbers *of = (numbers *)input;
    for (size_t at = of->n - 1; at > 0; --at) {
        size_t other = draw(&of->drawn) % (at + 1);
        uint64_t held = of->values[at];
        of->values[at] = of->values[other];
        of->values[other] = held;
    }
}

static void drop_numbers(void *input) {
    numbers *of = (numbers *)input;
    free(of->values);
    free(of);
}

static void swap(uint64_t *a, uint64_t *b) {
    uint64_t held = *a;
    *a = *b;
    *b = held;
}

static void quicksort_around(uint64_t *values, size_t n, size_t (*pick)(size_t)) {
    while (n > 1) {
        size_t last = n - 1;
        size_t place = 0;
        swap(&values[pick(n)], &values[last]);
        for (size_t at = 0; at < last; ++at) {
            if (values[at] < values[last]) {
                swap(&values[place++], &values[at]);
            }
        }
        swap(&values[place], &values[last]);
        /* The longer part goes on here, so that the stack stays small. */
        uint64_t *more = values + place + 1;
        size_t count = last - place;
        if (place < count) {
            quicksort_around(values, place, pick);
            values = more;
            n = count;
        } else {
            quicksort_around(more, count, pick);
            n = place;
        }
    }
}

static size_t first_of(size_t n) {
    (void)n;
    return 0;
}

static size_t middle_of(size_t n) { return n / 2; }

static void quicksort_by_the_first(void *input) {
    numbers *of = (numbers *)input;
    quicksort_around(of->values, of->n, first_of);
}

static void quicksort_by_the_middle(void *input) {
    numbers *of = (numbers *)input;
    quicksort_around(of->values, of->n, middle_of);
}

/* How many are different, by a table with open places after the taken ones. */
static void count_different(void *input) {
    numbers *of = (numbers *)input;
    size_t places = 1;
    while (places < of->n * 2) {
        places *= 2;
    }
    uint64_t *table = (uint64_t *)calloc(places, sizeof(uint64_t));
    size_t count = 0;
    for (size_t at = 0; at < of->n; ++at) {
        uint64_t held = of->values[at] + 1;
        size_t place = of->values[at] & (places - 1);
        while (table[place] != 0 && table[place] != held) {
            place = (place + 1) & (places - 1);
        }
        count += table[place] == 0;
        table[place] = held;
    }
    free(table);
    LANDAULET_BLACK_BOX(count);
}

typedef struct node {
    uint64_t value;
    struct node *below[2];
} node;

/* How deep a search tree gets that nobody balances. */
static void tree_insert(void *input) {
    numbers *of = (numbers *)input;
    node *nodes = (node *)calloc(of->n, sizeof(node));
    size_t deepest = 0;
    for (size_t at = 0; at < of->n; ++at) {
        nodes[at].value = of->values[at];
        node *now = &nodes[0];
        size_t deep = 0;
        while (at > 0) {
            node **next = &now->below[nodes[at].value >= now->value];
            ++deep;
            if (*next == NULL) {
                *next = &nodes[at];
                break;
            }
            now = *next;
        }
        deepest = deep > deepest ? deep : deepest;
    }
    free(nodes);
    LANDAULET_BLACK_BOX(deepest);
}

static void insertion_sort(void *input) {
    numbers *of = (numbers *)input;
    for (size_t end = 1; end < of->n; ++end) {
        for (size_t at = end; at > 0 && of->values[at - 1] > of->values[at]; --at) {
            swap(&of->values[at - 1], &of->values[at]);
        }
    }
}

static void sink(uint64_t *values, size_t n, size_t at) {
    for (;;) {
        size_t next = 2 * at + 1;
        if (next >= n) {
            return;
        }
        next += next + 1 < n && values[next + 1] > values[next];
        if (values[at] >= values[next]) {
            return;
        }
        swap(&values[at], &values[next]);
        at = next;
    }
}

static void heap_sort(void *input) {
    numbers *of = (numbers *)input;
    for (size_t at = of->n / 2; at-- > 0;) {
        sink(of->values, of->n, at);
    }
    for (size_t end = of->n; end-- > 1;) {
        swap(&of->values[0], &of->values[end]);
        sink(of->values, end, 0);
    }
}

static void largest(void *input) {
    numbers *of = (numbers *)input;
    uint64_t most = 0;
    for (size_t at = 0; at < of->n; ++at) {
        most = of->values[at] > most ? of->values[at] : most;
    }
    LANDAULET_BLACK_BOX(most);
}

/* A text says itself where it ends. */
typedef struct {
    char *text;
} words;

static void *build_text(const landaulet_sizes *sizes) {
    size_t n = landaulet_size_count(sizes, "n");
    uint64_t drawn = n * 2 + 1;
    words *of = (words *)malloc(sizeof(words));
    of->text = (char *)malloc(n + 1);
    for (size_t at = 0; at < n; ++at) {
        of->text[at] = "abcd"[draw(&drawn) % 4];
    }
    of->text[n] = '\0';
    return of;
}

static void drop_text(void *input) {
    words *of = (words *)input;
    free(of->text);
    free(of);
}

static size_t around(const char *text, size_t n, size_t low, size_t high) {
    while (high < n && text[low] == text[high]) {
        if (low == 0) {
            return high + 1;
        }
        --low;
        ++high;
    }
    return high - low - 1;
}

static void longest_palindrome(void *input) {
    words *of = (words *)input;
    size_t n = strlen(of->text);
    size_t longest = 0;
    for (size_t at = 0; at < n; ++at) {
        size_t odd = around(of->text, n, at, at);
        size_t even = around(of->text, n, at, at + 1);
        longest = odd > longest ? odd : longest;
        longest = even > longest ? even : longest;
    }
    LANDAULET_BLACK_BOX(longest);
}

/* A text with marks in it, as where a comment begins. */
static void *build_marked(const landaulet_sizes *sizes) {
    static const char *const k_pieces[] = {"<?x", "b?>", " a ", "c"};
    size_t n = landaulet_size_count(sizes, "n");
    uint64_t drawn = n * 2 + 1;
    words *of = (words *)malloc(sizeof(words));
    of->text = (char *)malloc(n + 1);
    for (size_t at = 0; at < n;) {
        const char *piece = k_pieces[draw(&drawn) % 4];
        for (; *piece != '\0' && at < n; ++piece) {
            of->text[at++] = *piece;
        }
    }
    of->text[n] = '\0';
    return of;
}

/* What is done with each letter that is kept. */
static uint64_t keep(uint64_t hash, char letter) {
    for (int round = 0; round < 32; ++round) {
        hash = (hash ^ (uint64_t)letter) * 1099511628211u;
    }
    return hash;
}

static uint64_t without_comments(const char *text, bool remembers) {
    uint64_t hash = 1;
    bool ends = true;
    while (*text != '\0') {
        if (ends && text[0] == '<' && text[1] == '?') {
            const char *end = text + 2;
            while (*end != '\0' && !(end[0] == '?' && end[1] == '>')) {
                ++end;
            }
            if (*end != '\0') {
                text = end + 2;
                continue;
            }
            ends = !remembers;
        }
        hash = keep(hash, *text++);
    }
    return hash;
}

/* Looks for the end of each comment, though there is none after the one before either. */
static void strip_comments(void *input) {
    LANDAULET_BLACK_BOX(without_comments(((words *)input)->text, false));
}

static void strip_comments_and_remember(void *input) {
    LANDAULET_BLACK_BOX(without_comments(((words *)input)->text, true));
}

/* A name, and a pattern such as `*ab*c`. */
typedef struct {
    char *name;
    char *pattern;
} named;

static void *build_named(const landaulet_sizes *sizes) {
    size_t n = landaulet_size_count(sizes, "n");
    uint64_t drawn = n * 2 + 1;
    named *of = (named *)malloc(sizeof(named));
    of->name = (char *)malloc(n + 1);
    of->pattern = (char *)malloc(n / 2 + 1);
    for (size_t at = 0; at < n; ++at) {
        of->name[at] = "abc"[draw(&drawn) % 3];
    }
    for (size_t at = 0; at < n / 2; ++at) {
        of->pattern[at] = at % 4 == 0 ? '*' : "abc"[draw(&drawn) % 3];
    }
    of->name[n] = '\0';
    of->pattern[n / 2] = '\0';
    return of;
}

static void drop_named(void *input) {
    named *of = (named *)input;
    free(of->name);
    free(of->pattern);
    free(of);
}

/* Goes back to every star before, each time that the rest does not match. */
static bool matches(const char *pattern, const char *name) {
    for (; *pattern != '*'; ++pattern, ++name) {
        if (*pattern != *name) {
            return false;
        }
        if (*pattern == '\0') {
            return true;
        }
    }
    for (;; ++name) {
        if (matches(pattern + 1, name)) {
            return true;
        }
        if (*name == '\0') {
            return false;
        }
    }
}

/* Goes back to the last star only. */
static bool matches_soon(const char *pattern, const char *name) {
    const char *star = NULL;
    const char *from = name;
    while (*name != '\0') {
        if (*pattern == '*') {
            star = pattern++;
            from = name;
        } else if (*pattern == *name) {
            ++pattern;
            ++name;
        } else if (star != NULL) {
            pattern = star + 1;
            name = ++from;
        } else {
            return false;
        }
    }
    while (*pattern == '*') {
        ++pattern;
    }
    return *pattern == '\0';
}

static void glob(void *input) {
    named *of = (named *)input;
    LANDAULET_BLACK_BOX(matches(of->pattern, of->name));
}

static void glob_by_the_last_star(void *input) {
    named *of = (named *)input;
    LANDAULET_BLACK_BOX(matches_soon(of->pattern, of->name));
}

static landaulet_bench on_marked(const char *name, landaulet_state_fn *work) {
    return (landaulet_bench){
        .name = name,
        .cost = "n",
        .rounds = 1,
        .points = landaulet_points_doubling("n", 16, 2048),
        .build = build_marked,
        .work = work,
        .drop = drop_text,
    };
}

static landaulet_bench on_names(const char *name, landaulet_state_fn *work) {
    return (landaulet_bench){
        .name = name,
        .cost = "n^2",
        .rounds = 1,
        .points = landaulet_points_doubling("n", 16, 256),
        .build = build_named,
        .work = work,
        .drop = drop_named,
    };
}

static landaulet_bench on_numbers(const char *name, const char *cost, landaulet_state_fn *work) {
    return (landaulet_bench){
        .name = name,
        .cost = cost,
        .rounds = 32,
        .points = landaulet_points_doubling("n", 16, 256),
        .build = build_numbers,
        .fresh = shuffle,
        .work = work,
        .drop = drop_numbers,
    };
}

static landaulet_bench on_text(const char *name, const char *cost, landaulet_state_fn *work) {
    return (landaulet_bench){
        .name = name,
        .cost = cost,
        .rounds = 1,
        .points = landaulet_points_doubling("n", 16, 256),
        .build = build_text,
        .work = work,
        .drop = drop_text,
    };
}

static void beaten(landaulet_suite *suite, landaulet_bench bench) {
    landaulet_suite_add(suite, bench);
}

static void holds(landaulet_suite *suite, landaulet_bench bench) {
    landaulet_suite_add(suite, bench);
}

int main(int argc, char **argv) {
    landaulet_suite suite;
    landaulet_suite_init(&suite);
    beaten(&suite, on_numbers("quicksort_by_the_first", "n * log(n)", quicksort_by_the_first));
    beaten(&suite, on_numbers("quicksort_by_the_middle", "n * log(n)", quicksort_by_the_middle));
    beaten(&suite, on_numbers("count_different", "n", count_different));
    beaten(&suite, on_numbers("tree_insert", "n * log(n)", tree_insert));
    beaten(&suite, on_text("longest_palindrome", "n", longest_palindrome));
    beaten(&suite, on_marked("strip_comments", strip_comments));
    beaten(&suite, on_names("glob", glob));
    holds(&suite, on_numbers("insertion_sort", "n^2", insertion_sort));
    holds(&suite, on_numbers("heap_sort", "n * log(n)", heap_sort));
    holds(&suite, on_numbers("largest", "n", largest));
    holds(&suite, on_marked("strip_comments_and_remember", strip_comments_and_remember));
    holds(&suite, on_names("glob_by_the_last_star", glob_by_the_last_star));
    int code = landaulet_suite_main(&suite, argc, argv);
    landaulet_suite_free(&suite);
    return code;
}
