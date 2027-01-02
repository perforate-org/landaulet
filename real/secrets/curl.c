/* curl: comparing what one logs in with, and the same that stops at the first letter that differs.
 * */

#include "secret.h"

#include "curl_setup.h"
#include "strcase.h"

static void timestrcmp(void *input) {
    texts *of = (texts *)input;
    LANDAULET_BLACK_BOX(Curl_timestrcmp(of->secret, of->known));
}

static void safecmp(void *input) {
    texts *of = (texts *)input;
    LANDAULET_BLACK_BOX(Curl_safecmp(of->secret, of->known));
}

int main(int argc, char **argv) {
    const landaulet_bench benches[] = {
        secret_bench("Curl_timestrcmp", DOUBLING(8, 64), build_texts, timestrcmp, drop_texts),
        secret_bench("Curl_safecmp", DOUBLING(8, 64), build_texts, safecmp, drop_texts),
    };
    return ANSWER(benches);
}
