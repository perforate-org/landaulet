/* PyCryptodome. Taking off the padding was moved to C, and made to take as long always, in 3.19.1:
 * CVE-2023-52323. */

#include "secret.h"

#include "AES.c"
#include "pkcs1_decode.c"

static void unpad(void *input) {
    given *of = (given *)input;
    LANDAULET_BLACK_BOX(pkcs1_decode(of->secret, of->n, of->known, 8, 0, of->room));
}

/* By tables, as known. */
static void aes(void *input) {
    given *of = (given *)input;
    BlockBase *cipher = NULL;
    AES_start_operation(of->secret, 16, (void *)&cipher);
    AES_encrypt(cipher, of->known, of->room, 16);
    AES_stop_operation(cipher);
}

int main(int argc, char **argv) {
    const landaulet_bench benches[] = {
        secret_bench("pkcs1_decode", DOUBLING(32, 128), build_padded, unpad, drop_given),
        on_bytes("AES_encrypt", DOUBLING(16, 32), aes),
    };
    return ANSWER(benches);
}
