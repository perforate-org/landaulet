/* cmark-gfm: Markdown to HTML. Each text is of pieces that have to do with one of the mistakes of
 * CVE-2023-22483 and CVE-2022-39209, in any order. */

#include "search.h"

#include "cmark-gfm-core-extensions.h"
#include "cmark-gfm.h"

typedef struct {
    size_t n;
    char *text;
    const char *extension;
} markdown;

static const char *const k_processing[] = {"<?x", " a ", "b?>", "\n", NULL};
static const char *const k_headers[] = {"|-\n", "t>|-\n", "x\n", "a|b\n", NULL};
static const char *const k_emphasis[] = {"*t ", "_t*_ ", "a ", "**b** ", NULL};
static const char *const k_cells[] = {"|", "y", " ", "|\n", NULL};
static const char *const k_www[] = {"z_www.", "a.b ", "www.c", " ", NULL};
static const char *const k_references[] = {"[f]\n", "[f]: u\n", "a ", "\n", NULL};
static const char *const k_ends[] = {"www.a", ")", "(", " b ", NULL};
static const char *const k_rows[] = {":-\n", ":\n", "a\n", "|b\n", NULL};
static const char *const k_urls[] = {"<http://s", "> ", "a ", "t", NULL};
static const char *const k_strikes[] = {"~e", ",z~~", "~~a~~ ", "b ", NULL};

static void *build_of(const landaulet_sizes *sizes, const char *start, const char *const *pieces,
                      const char *extension) {
    markdown *of = (markdown *)malloc(sizeof(markdown));
    of->n = landaulet_size_count(sizes, "n");
    of->text = (char *)malloc(of->n + 1);
    of->extension = extension;
    strncpy(of->text, start, of->n);
    size_t kinds = 0;
    while (pieces[kinds] != NULL) {
        ++kinds;
    }
    uint32_t state = (uint32_t)of->n;
    for (size_t at = strlen(start); at < of->n;) {
        const char *piece = pieces[draw(&state) % kinds];
        strncpy(of->text + at, piece, of->n - at);
        at += strlen(piece);
    }
    of->text[of->n] = '\0';
    return of;
}

#define BUILD(name, start, extension)                                                              \
    static void *build_##name(const landaulet_sizes *sizes) {                                      \
        return build_of(sizes, start, k_##name, extension);                                        \
    }

BUILD(processing, "-", "")
BUILD(headers, "", "table")
BUILD(emphasis, "", "")
BUILD(cells, "x\n| - |\n", "table")
BUILD(www, "", "autolink")
BUILD(references, "[f]: u\n", "")
BUILD(ends, "www.", "autolink")
BUILD(rows, ":-\n", "table")
BUILD(urls, "", "autolink")
BUILD(strikes, "", "strikethrough")

static void drop(void *input) {
    markdown *of = (markdown *)input;
    free(of->text);
    free(of);
}

static void convert(void *input) {
    markdown *of = (markdown *)input;
    cmark_gfm_core_extensions_ensure_registered();
    cmark_parser *parser = cmark_parser_new(CMARK_OPT_DEFAULT);
    cmark_syntax_extension *extension = cmark_find_syntax_extension(of->extension);
    if (extension != NULL) {
        cmark_parser_attach_syntax_extension(parser, extension);
    }
    cmark_parser_feed(parser, of->text, strlen(of->text));
    cmark_node *document = cmark_parser_finish(parser);
    char *html =
        cmark_render_html(document, CMARK_OPT_DEFAULT, cmark_parser_get_syntax_extensions(parser));
    LANDAULET_BLACK_BOX(html[0]);
    free(html);
    cmark_node_free(document);
    cmark_parser_free(parser);
}

int main(int argc, char **argv) {
#define BENCH(name) search_bench(#name, "n", build_##name, convert, drop)
    const landaulet_bench benches[] = {
        BENCH(processing), BENCH(headers), BENCH(emphasis), BENCH(cells), BENCH(www),
        BENCH(references), BENCH(ends),    BENCH(rows),     BENCH(urls),  BENCH(strikes),
    };
    return ANSWER(benches);
}
