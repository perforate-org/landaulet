/* Mbed TLS: base64 of a secret, AES, comparing and raising to a secret power. */

#include "secret.h"

#include "mbedtls/aes.h"
#include "mbedtls/base64.h"
#include "mbedtls/bignum.h"

/* To base64 and back, so that the text is always a right one. Both looked up each letter at its
 * place in a table before CVE-2021-24119 was put right. */
static void encode(void *input) {
    given *of = (given *)input;
    size_t len = 0;
    mbedtls_base64_encode(of->room, 4 * of->n + 8, &len, of->secret, of->n);
}

static void encode_and_decode(void *input) {
    given *of = (given *)input;
    size_t len = 0;
    mbedtls_base64_encode(of->room, 2 * of->n + 8, &len, of->secret, of->n);
    mbedtls_base64_decode(of->room + 2 * of->n + 8, of->n, &len, of->room, len);
}

/* By tables, as known. */
static void aes(void *input) {
    given *of = (given *)input;
    mbedtls_aes_context context;
    mbedtls_aes_init(&context);
    mbedtls_aes_setkey_enc(&context, of->secret, 128);
    mbedtls_aes_crypt_ecb(&context, MBEDTLS_AES_ENCRYPT, of->known, of->room);
}

/* By windows that slide along the exponent: CVE-2021-36647 and others. */
static void raise(void *input) {
    given *of = (given *)input;
    mbedtls_mpi base, exponent, modulus, result;
    mbedtls_mpi_init(&base);
    mbedtls_mpi_init(&exponent);
    mbedtls_mpi_init(&modulus);
    mbedtls_mpi_init(&result);
    mbedtls_mpi_read_binary(&exponent, of->secret, of->n);
    mbedtls_mpi_read_binary(&modulus, of->known, of->n);
    mbedtls_mpi_set_bit(&modulus, 0, 1);
    mbedtls_mpi_lset(&base, 3);
    mbedtls_mpi_exp_mod(&result, &base, &exponent, &modulus, NULL);
    mbedtls_mpi_free(&base);
    mbedtls_mpi_free(&exponent);
    mbedtls_mpi_free(&modulus);
    mbedtls_mpi_free(&result);
}

int main(int argc, char **argv) {
    const landaulet_bench benches[] = {
        on_bytes("base64_encode", DOUBLING(12, 96), encode),
        on_bytes("base64_decode", DOUBLING(12, 96), encode_and_decode),
        on_bytes("aes_crypt_ecb", DOUBLING(16, 32), aes),
        on_bytes("mpi_exp_mod", DOUBLING(16, 32), raise),
    };
    return ANSWER(benches);
}
