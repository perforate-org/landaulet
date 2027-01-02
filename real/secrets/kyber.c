/* Kyber of PQClean. Before KyberSlash was put right, it divided what is secret. */

#include "secret.h"

#include "poly.h"
#include "polyvec.h"
#include "verify.h"

#define KYBER(name) PQCLEAN_KYBER768_CLEAN_##name

typedef struct {
    polyvec secret;
    uint8_t room[2048];
} polys;

static void *build_polys(const landaulet_sizes *sizes) {
    (void)sizes;
    polys *of = (polys *)calloc(1, sizeof(polys));
    int16_t *all = of->secret.vec[0].coeffs;
    for (size_t at = 0; at < KYBER_K * KYBER_N; ++at) {
        all[at] = (int16_t)(at * 97 % KYBER_Q);
    }
    return of;
}

static void tomsg(void *input) {
    polys *of = (polys *)input;
    KYBER(poly_tomsg)(of->room, &of->secret.vec[0]);
}

static void compress(void *input) {
    polys *of = (polys *)input;
    KYBER(poly_compress)(of->room, &of->secret.vec[0]);
}

static void compress_all(void *input) {
    polys *of = (polys *)input;
    KYBER(polyvec_compress)(of->room, &of->secret);
}

/* clang may make a branch of each bit. */
static void frommsg(void *input) {
    given *of = (given *)input;
    poly made;
    KYBER(poly_frommsg)(&made, of->secret);
    LANDAULET_BLACK_BOX(made.coeffs[7]);
}

static void verify(void *input) {
    given *of = (given *)input;
    LANDAULET_BLACK_BOX(KYBER(verify)(of->secret, of->known, of->n));
}

int main(int argc, char **argv) {
    const landaulet_bench benches[] = {
        secret_bench("poly_tomsg", DOUBLING(32, 64), build_polys, tomsg, free),
        secret_bench("poly_compress", DOUBLING(32, 64), build_polys, compress, free),
        secret_bench("polyvec_compress", DOUBLING(32, 64), build_polys, compress_all, free),
        on_bytes("poly_frommsg", DOUBLING(32, 64), frommsg),
        on_bytes("verify", DOUBLING(32, 128), verify),
    };
    return ANSWER(benches);
}
