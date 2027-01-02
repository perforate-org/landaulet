/* libsecp256k1. What clang 14 and later made of it gave keys away in ECDH before 0.3.1. */

#include "secret.h"

#define CONCAT(a, b) a##b
#define JOIN(a, b) CONCAT(a, b)
#define SECP(name) JOIN(PREFIX, name)

#include "secp256k1.h"
#include "secp256k1_ecdh.h"
#include "secp256k1_preallocated.h"

/* As packaged, the library leaves these to its user. */
void SECP(default_illegal_callback_fn)(const char *message, void *data) {
    (void)message, (void)data;
    abort();
}

void SECP(default_error_callback_fn)(const char *message, void *data) {
    (void)message, (void)data;
    abort();
}

typedef struct {
    uint8_t *secret;
    SECP(context) * context;
    SECP(pubkey) other;
    uint8_t room[64];
} keys;

static void *build_keys(const landaulet_sizes *sizes) {
    (void)sizes;
    keys *of = (keys *)calloc(1, sizeof(keys));
    uint8_t other[32];
    of->secret = (uint8_t *)malloc(32);
    fill(of->secret, 32, 1);
    fill(other, 32, 2);
    void *room = malloc(SECP(context_preallocated_size)(SECP256K1_CONTEXT_NONE));
    of->context = SECP(context_preallocated_create)(room, SECP256K1_CONTEXT_NONE);
    if (!SECP(ec_pubkey_create)(of->context, &of->other, other)) {
        abort();
    }
    return of;
}

static void drop_keys(void *input) {
    keys *of = (keys *)input;
    free(of->context);
    free(of->secret);
    free(of);
}

static void ecdh(void *input) {
    keys *of = (keys *)input;
    LANDAULET_BLACK_BOX(SECP(ecdh)(of->context, of->room, &of->other, of->secret, NULL, NULL));
}

static void pubkey(void *input) {
    keys *of = (keys *)input;
    SECP(pubkey) made;
    LANDAULET_BLACK_BOX(SECP(ec_pubkey_create)(of->context, &made, of->secret));
}

int main(int argc, char **argv) {
    const landaulet_bench benches[] = {
        secret_bench("ecdh", DOUBLING(32, 64), build_keys, ecdh, drop_keys),
        secret_bench("ec_pubkey_create", DOUBLING(32, 64), build_keys, pubkey, drop_keys),
    };
    return ANSWER(benches);
}
