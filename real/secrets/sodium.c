/* libsodium, which says of these that they take as long whatever they are given. */

#include "secret.h"

#include <sodium.h>

static void compare(void *input) {
    given *of = (given *)input;
    LANDAULET_BLACK_BOX(sodium_memcmp(of->secret, of->known, of->n));
}

static void order(void *input) {
    given *of = (given *)input;
    LANDAULET_BLACK_BOX(sodium_compare(of->secret, of->known, of->n));
}

static void is_zero(void *input) {
    given *of = (given *)input;
    LANDAULET_BLACK_BOX(sodium_is_zero(of->secret, of->n));
}

static void increment(void *input) {
    given *of = (given *)input;
    sodium_increment(of->secret, of->n);
}

static void bin2hex(void *input) {
    given *of = (given *)input;
    sodium_bin2hex((char *)of->room, 2 * of->n + 1, of->secret, of->n);
}

static void bin2base64(void *input) {
    given *of = (given *)input;
    sodium_bin2base64((char *)of->room, 4 * of->n, of->secret, of->n,
                      sodium_base64_VARIANT_ORIGINAL);
}

/* The secret ends in a mark, so that it is always padded as it should be. */
static void unpad(void *input) {
    given *of = (given *)input;
    size_t len = 0;
    LANDAULET_BLACK_BOX(sodium_unpad(&len, of->secret, of->n, of->n));
    LANDAULET_BLACK_BOX(len);
}

static void verify(void *input) {
    given *of = (given *)input;
    LANDAULET_BLACK_BOX(crypto_verify_32(of->secret, of->known));
}

static void scalarmult(void *input) {
    given *of = (given *)input;
    LANDAULET_BLACK_BOX(crypto_scalarmult_curve25519(of->room, of->secret, of->known));
}

int main(int argc, char **argv) {
    const landaulet_bench benches[] = {
        on_bytes("sodium_memcmp", DOUBLING(16, 128), compare),
        on_bytes("sodium_compare", DOUBLING(16, 128), order),
        on_bytes("sodium_is_zero", DOUBLING(16, 128), is_zero),
        on_bytes("sodium_increment", DOUBLING(16, 128), increment),
        on_bytes("sodium_bin2hex", DOUBLING(16, 128), bin2hex),
        on_bytes("sodium_bin2base64", DOUBLING(16, 128), bin2base64),
        on_bytes("sodium_unpad", DOUBLING(16, 128), unpad),
        on_bytes("crypto_verify_32", DOUBLING(32, 64), verify),
        on_bytes("crypto_scalarmult_curve25519", DOUBLING(32, 64), scalarmult),
    };
    return ANSWER(benches);
}
