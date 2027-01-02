/* OpenSSL without its assembly. */

#include "secret.h"

#include <openssl/aes.h>
#include <openssl/bn.h>
#include <openssl/crypto.h>
#include <openssl/rsa.h>

/* Copied as many bytes as the message has, and told of a mistake, before that was put right. */
static void unpad(void *input) {
    given *of = (given *)input;
    const int n = (int)of->n;
    LANDAULET_BLACK_BOX(RSA_padding_check_PKCS1_type_2(of->room, n, of->secret, n, n));
}

static void compare(void *input) {
    given *of = (given *)input;
    LANDAULET_BLACK_BOX(CRYPTO_memcmp(of->secret, of->known, of->n));
}

/* By tables, as known. */
static void aes(void *input) {
    given *of = (given *)input;
    AES_KEY key;
    AES_set_encrypt_key(of->secret, 128, &key);
    AES_encrypt(of->known, of->room, &key);
}

/* The highest bit of the exponent is set, so that its length tells nothing. */
static void raise_by(given *of, int (*how)(BIGNUM *, const BIGNUM *, const BIGNUM *, const BIGNUM *,
                                           BN_CTX *, BN_MONT_CTX *)) {
    BN_CTX *context = BN_CTX_new();
    BIGNUM *modulus = BN_bin2bn(of->known, (int)of->n, NULL);
    BIGNUM *base = BN_bin2bn(of->known + 1, (int)of->n - 1, NULL);
    BIGNUM *result = BN_new();
    memcpy(of->room, of->secret, of->n);
    of->room[0] |= 0x80;
    BIGNUM *exponent = BN_bin2bn(of->room, (int)of->n, NULL);
    BN_set_bit(modulus, 0);
    BN_set_bit(modulus, 8 * (int)of->n - 1);
    BN_MONT_CTX *mont = BN_MONT_CTX_new();
    BN_MONT_CTX_set(mont, modulus, context);
    how(result, base, exponent, modulus, context, mont);
    BN_MONT_CTX_free(mont);
    BN_free(exponent);
    BN_free(result);
    BN_free(base);
    BN_free(modulus);
    BN_CTX_free(context);
}

static void raise(void *input) { raise_by((given *)input, BN_mod_exp_mont); }

static void raise_consttime(void *input) { raise_by((given *)input, BN_mod_exp_mont_consttime); }

int main(int argc, char **argv) {
    const landaulet_bench benches[] = {
        secret_bench("RSA_padding_check_PKCS1_type_2", DOUBLING(32, 128), build_padded, unpad,
                     drop_given),
        on_bytes("CRYPTO_memcmp", DOUBLING(16, 128), compare),
        on_bytes("AES_encrypt", DOUBLING(16, 32), aes),
        on_bytes("BN_mod_exp_mont", DOUBLING(32, 64), raise),
        on_bytes("BN_mod_exp_mont_consttime", DOUBLING(32, 64), raise_consttime),
    };
    return ANSWER(benches);
}
