// Functions that are given a secret: some do the same whatever it is, and others give it away by what
// they do. landaulet finds out which.
//
//     g++ -std=c++17 -O2 -g -Icpp cpp/examples/secrets.cpp -o /tmp/secrets
//     landaulet measure -- /tmp/secrets

#include "landaulet.hpp"

#include <array>
#include <cstddef>
#include <cstdint>
#include <memory>
#include <string>
#include <string_view>
#include <tuple>
#include <utility>
#include <vector>

namespace {

// Landaulet looks at what the function is given, so that the compiler is not to put it into its callers.
#define APART __attribute__((noinline))

using Bytes = std::vector<std::uint8_t>;

Bytes bytes(std::size_t count, std::uint8_t seed) {
    Bytes all;
    for (std::size_t at = 0; at < count; ++at) {
        all.push_back(seed);
        seed = static_cast<std::uint8_t>(seed * 141 + 59);
    }
    return all;
}

/// Keeps the compiler from finding out what a number may be, and so from making a branch of it.
std::uint64_t hidden(std::uint64_t value) {
    asm("" : "+r"(value));
    return value;
}

/// Stops at the first byte that is wrong.
APART bool equal_by_operator(const Bytes& key, const Bytes& guess) { return key == guess; }

/// Looks at all bytes, whatever they are.
APART bool equal_in_all(const Bytes& key, const Bytes& guess) {
    std::uint8_t differ = 0;
    for (std::size_t at = 0; at < key.size(); ++at) {
        differ |= key[at] ^ guess[at];
    }
    return differ == 0;
}

/// A password, letter by letter.
APART bool is_password(std::string_view password, std::string_view typed) {
    return password == typed;
}

struct Cipher {
    std::array<std::uint8_t, 16> key;
    std::array<std::uint8_t, 256> table;
};

/// Where it reads is what it is given.
APART std::uint32_t substitute(const Cipher& cipher) {
    std::uint32_t sum = 0;
    for (const auto byte : cipher.key) {
        sum = sum * 31 + cipher.table[byte];
    }
    return sum;
}

/// Nothing but sums and turns.
APART std::uint32_t mixed(const Cipher& cipher) {
    std::uint32_t sum = 7;
    for (const auto byte : cipher.key) {
        sum = ((sum << 5U) | (sum >> 27U)) ^ byte;
    }
    return sum;
}

using Raised = std::tuple<std::uint64_t, std::uint64_t, std::uint32_t>;

/// Multiplies where a bit is set.
APART std::uint64_t power(std::uint64_t base, std::uint64_t exponent, std::uint32_t bits) {
    std::uint64_t result = 1;
    for (std::uint32_t bit = 0; bit < bits; ++bit) {
        if ((hidden(exponent >> bit) & 1U) != 0) {
            result = result * base % 4294967291U;
        }
        base = base * base % 4294967291U;
    }
    return result;
}

using Poly = std::unique_ptr<std::uint32_t[]>;

/// Divides what is secret.
APART void compress(Poly& poly, std::size_t count, std::uint32_t by) {
    for (std::size_t at = 0; at < count; ++at) {
        poly[at] = ((poly[at] << 1U) + by / 2) / by & 1U;
    }
}

/// The same by a product and a shift.
APART void compress_by_shifting(Poly& poly, std::size_t count) {
    for (std::size_t at = 0; at < count; ++at) {
        const auto product = std::uint64_t{(poly[at] << 1U) + 1664} * 80635;
        poly[at] = static_cast<std::uint32_t>(product >> 28U) & 1U;
    }
}

template <typename S, typename Build, typename Work>
landaulet::Entry bench(const char* name, const char* cost, Build build, Work work) {
    return landaulet::Bench<S>(landaulet::Declared(name, cost),
                               landaulet::Points::doubling("n", 8, 128), build)
        .run(work);
}

template <typename Equal>
landaulet::Entry on_two(const char* name, Equal equal) {
    using Two = std::pair<Bytes, Bytes>;
    return bench<Two>(
        name, "n, constant_time: key",
        [](const landaulet::Sizes& sizes) {
            return Two{bytes(sizes.count("n"), 1), bytes(sizes.count("n"), 2)};
        },
        [equal](Two& two) { landaulet::black_box(equal(two.first, two.second)); });
}

template <typename Encrypt>
landaulet::Entry on_cipher(const char* name, Encrypt encrypt) {
    return bench<Cipher>(
        name, "1, constant_time: key",
        [](const landaulet::Sizes&) {
            Cipher cipher{};
            const auto all = bytes(256, 7);
            std::copy(all.begin(), all.end(), cipher.table.begin());
            std::copy_n(all.begin() + 1, cipher.key.size(), cipher.key.begin());
            return cipher;
        },
        [encrypt](Cipher& cipher) { landaulet::black_box(encrypt(cipher)); });
}

template <typename Compress>
landaulet::Entry on_poly(const char* name, Compress compress) {
    using Counted = std::pair<Poly, std::size_t>;
    return bench<Counted>(
        name, "n, constant_time: poly",
        [](const landaulet::Sizes& sizes) {
            const auto count = sizes.count("n");
            auto poly = std::make_unique<std::uint32_t[]>(count);
            for (std::size_t at = 0; at < count; ++at) {
                poly[at] = static_cast<std::uint32_t>(at * 97 % 3329);
            }
            return Counted{std::move(poly), count};
        },
        [compress](Counted& input) { compress(input.first, input.second); });
}

landaulet::Entry on_password() {
    using Two = std::pair<std::string, std::string>;
    return bench<Two>(
        "is_password", "n, constant_time: password",
        [](const landaulet::Sizes& sizes) {
            return Two{std::string(sizes.count("n"), 'p'), std::string(sizes.count("n"), 'q')};
        },
        [](Two& two) { landaulet::black_box(is_password(two.first, two.second)); });
}

landaulet::Entry on_power() {
    return bench<Raised>(
        "power", "n, constant_time: exponent",
        [](const landaulet::Sizes& sizes) {
            return Raised{3, 11, static_cast<std::uint32_t>(sizes.count("n") / 4)};
        },
        [](Raised& it) {
            landaulet::black_box(power(std::get<0>(it), std::get<1>(it), std::get<2>(it)));
        });
}

}  // namespace

int main(int argc, char** argv) {
    landaulet::Suite suite;
    suite.with(on_two("equal_by_operator", equal_by_operator))
        .with(on_two("equal_in_all", equal_in_all))
        .with(on_password())
        .with(on_cipher("substitute", substitute))
        .with(on_cipher("mixed", mixed))
        .with(on_power())
        .with(on_poly("compress",
                      [](Poly& poly, std::size_t count) {
                          compress(poly, count, static_cast<std::uint32_t>(hidden(3329)));
                      }))
        .with(on_poly("compress_by_shifting", compress_by_shifting));
    return suite.main(argc, argv);
}
