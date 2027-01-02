// Crypto++ 5.6.0. How it took off a padding stopped at the first zero.

#include "landaulet.hpp"

#include "misc.h"
#include "pkcspad.h"
#include "algparam.h"

#include <cstddef>
#include <vector>

namespace {

using Bytes = std::vector<unsigned char>;

struct Given {
    Bytes secret;
    Bytes known;
    Bytes room;
};

Bytes bytes(std::size_t count, unsigned char seed) {
    Bytes all;
    for (std::size_t at = 0; at < count; ++at) {
        all.push_back(seed);
        seed = static_cast<unsigned char>(seed * 141 + 59);
    }
    return all;
}

Given given(const landaulet::Sizes& sizes) {
    const auto n = sizes.count("n");
    return {bytes(n, 1), bytes(n, 2), Bytes(n)};
}

Given padded(const landaulet::Sizes& sizes) {
    auto it = given(sizes);
    for (auto& byte : it.secret) {
        byte |= 1;
    }
    it.secret[0] = 2;
    it.secret[it.secret.size() / 2] = 0;
    return it;
}

template <typename Build, typename Work>
landaulet::Entry bench(const char* name, Build build, Work work) {
    return landaulet::Bench<Given>(landaulet::Declared(name, "n^3, constant_time: secret"),
                                   landaulet::Points::doubling("n", 32, 128), build)
        .rounds(4)
        .run(work);
}

}  // namespace

int main(int argc, char** argv) {
    landaulet::Suite suite;
    suite
        .with(bench("VerifyBufsEqual", given,
                    [](Given& it) {
                        landaulet::black_box(CryptoPP::VerifyBufsEqual(
                            it.secret.data(), it.known.data(), it.known.size()));
                    }))
        .with(bench("Unpad", padded,
                    [](Given& it) {
                        const CryptoPP::PKCS_EncryptionPaddingScheme scheme;
                        const auto result = scheme.Unpad(it.secret.data(), 8 * it.secret.size(),
                                                         it.room.data(), CryptoPP::g_nullNameValuePairs);
                        landaulet::black_box(result.messageLength);
                    }));
    return suite.main(argc, argv);
}
