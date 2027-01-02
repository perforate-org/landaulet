/* Redis: comparing passwords, which are not to be given away. */

#include "secret.h"

int time_independent_strcmp(char *a, char *b);

static void compare(void *input) {
    texts *of = (texts *)input;
    LANDAULET_BLACK_BOX(time_independent_strcmp(of->secret, of->known));
}

int main(int argc, char **argv) {
    const landaulet_bench benches[] = {
        secret_bench("time_independent_strcmp", DOUBLING(8, 64), build_texts, compare, drop_texts),
    };
    return ANSWER(benches);
}
