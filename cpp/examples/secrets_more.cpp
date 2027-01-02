// More functions that are given a secret, written once landaulet was right about all in `secrets.cpp`.
// What it made of them the first time is in `crates/cli/tests/secrets.md`.
//
//     g++ -std=c++17 -O2 -g -Icpp cpp/examples/secrets_more.cpp -o /tmp/secrets_more
//     landaulet measure -- /tmp/secrets_more

#include "landaulet.hpp"

#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <memory>
#include <numeric>
#include <string>
#include <tuple>
#include <unordered_map>
#include <utility>
#include <vector>

namespace {

// Landaulet looks at what the function is given, so that the compiler is not to put it into its callers.
#define APART __attribute__((noinline))

using Key = std::array<std::uint8_t, 32>;
using Limbs = std::vector<std::uint64_t>;
using Codes = std::unordered_map<std::uint32_t, std::uint32_t>;

/// Keeps the compiler from finding out what a number may be, and so from making a branch of it.
std::uint64_t hidden(std::uint64_t value) {
    asm("" : "+r"(value));
    return value;
}

/// The standard library stops at the first difference.
APART bool same_key(const Key& key, const Key& other) {
    return std::equal(key.begin(), key.end(), other.begin());
}

/// What differs is put together before anyone looks at it.
APART bool same_key_in_all(const Key& key, const Key& other) {
    const auto differ =
        std::inner_product(key.begin(), key.end(), other.begin(), 0U,
                           [](unsigned a, unsigned b) { return a | b; },
                           [](unsigned a, unsigned b) { return a ^ b; });
    return differ == 0;
}

APART std::size_t place_of(const std::string& alphabet, char sought) { return alphabet.find(sought); }

/// Which of two it is, without a branch.
APART void swap_if(Limbs& a, Limbs& b, std::uint64_t bit) {
    const auto mask = hidden(0 - (bit & 1U));
    for (std::size_t at = 0; at < a.size(); ++at) {
        const auto change = (a[at] ^ b[at]) & mask;
        a[at] ^= change;
        b[at] ^= change;
    }
}

/// The same by a branch.
APART void swap_if_asked(Limbs& a, Limbs& b, std::uint64_t bit) {
    if ((bit & 1U) != 0) {
        a.swap(b);
    }
}

APART void in_order(Limbs& scores) { std::sort(scores.begin(), scores.end()); }

APART std::uint64_t total(const Limbs& scores) {
    return std::accumulate(scores.begin(), scores.end(), std::uint64_t{0});
}

APART std::uint64_t greatest(const Limbs& scores) {
    std::uint64_t most = 0;
    for (const auto score : scores) {
        const auto is_more = hidden((most - score) >> 63U);
        most ^= (most ^ score) & (0 - is_more);
    }
    return most;
}

APART std::uint32_t decoded(const Codes& codes, std::uint32_t code) {
    const auto found = codes.find(code);
    return found == codes.end() ? 0 : found->second;
}

/// An account as a class keeps it to itself.
class Account {
public:
    Account(std::string owner, std::uint32_t pin) : owner_(std::move(owner)), pin_(pin) {}

    /// Digit by digit.
    APART bool opens(std::uint32_t typed) const {
        auto pin = pin_;
        for (int digit = 0; digit < 6; ++digit) {
            if (pin % 10 != typed % 10) {
                return false;
            }
            pin /= 10;
            typed /= 10;
        }
        return true;
    }

    APART bool opens_at_once(std::uint32_t typed) const { return hidden(pin_ ^ typed) == 0; }

private:
    std::string owner_;
    std::uint32_t pin_;
};

struct Row {
    std::uint32_t id;
    std::uint16_t salary;
    std::string name;
};

/// How many earn more than some.
APART std::size_t rich(const std::vector<Row>& rows, std::uint16_t than) {
    std::size_t count = 0;
    for (const auto& row : rows) {
        if (row.salary > than) {
            count += row.name.size() + hidden(row.id);
        }
    }
    return count;
}

APART std::uint64_t paid(const std::vector<Row>& rows) {
    std::uint64_t sum = 0;
    for (const auto& row : rows) {
        sum += row.salary;
    }
    return sum;
}

template <typename S, typename Build, typename Work>
landaulet::Entry bench(const char* name, const char* cost, Build build, Work work) {
    return landaulet::Bench<S>(landaulet::Declared(name, cost),
                               landaulet::Points::doubling("n", 8, 64), build)
        .run(work);
}

template <typename Same>
landaulet::Entry on_keys(const char* name, Same same) {
    struct Two {
        Key key;
        Key other;
    };
    return bench<Two>(
        name, "1, constant_time: key",
        [](const landaulet::Sizes&) {
            Two two{};
            std::iota(two.key.begin(), two.key.end(), std::uint8_t{1});
            std::iota(two.other.begin(), two.other.end(), std::uint8_t{90});
            return two;
        },
        [same](Two& two) { landaulet::black_box(same(two.key, two.other)); });
}

Limbs limbs(const landaulet::Sizes& sizes, std::uint64_t by) {
    Limbs all(sizes.count("n"));
    for (std::size_t at = 0; at < all.size(); ++at) {
        all[at] = at * by % 1009;
    }
    return all;
}

template <typename Swap>
landaulet::Entry on_swapped(const char* name, const char* cost, Swap swap) {
    using Swapped = std::tuple<Limbs, Limbs, std::uint64_t>;
    return bench<Swapped>(
        name, cost,
        [](const landaulet::Sizes& sizes) {
            return Swapped{limbs(sizes, 17), limbs(sizes, 23), 1};
        },
        [swap](Swapped& it) { swap(std::get<0>(it), std::get<1>(it), std::get<2>(it)); });
}

template <typename Work>
landaulet::Entry on_scores(const char* name, const char* cost, Work work) {
    return bench<Limbs>(
        name, cost, [](const landaulet::Sizes& sizes) { return limbs(sizes, 31); }, work);
}

template <typename Opens>
landaulet::Entry on_account(const char* name, Opens opens) {
    using Opened = std::pair<Account, std::uint32_t>;
    return bench<Opened>(
        name, "1, constant_time: pin_",
        [](const landaulet::Sizes&) { return Opened{Account("somebody", 123456), 654321}; },
        [opens](Opened& it) { landaulet::black_box(opens(it.first, it.second)); });
}

template <typename Work>
landaulet::Entry on_rows(const char* name, Work work) {
    return bench<std::vector<Row>>(
        name, "n, constant_time: salary",
        [](const landaulet::Sizes& sizes) {
            std::vector<Row> rows;
            for (std::uint32_t at = 0; at < sizes.count("n"); ++at) {
                rows.push_back({at, static_cast<std::uint16_t>(at * 37 % 500), "name"});
            }
            return rows;
        },
        [work](std::vector<Row>& rows) { landaulet::black_box(work(rows)); });
}

landaulet::Entry on_codes() {
    using Coded = std::pair<Codes, std::uint32_t>;
    return bench<Coded>(
        "decoded", "1, constant_time: code",
        [](const landaulet::Sizes& sizes) {
            Codes codes;
            for (std::uint32_t at = 0; at < sizes.count("n"); ++at) {
                codes.emplace(at * 7, at);
            }
            return Coded{std::move(codes), 14};
        },
        [](Coded& it) { landaulet::black_box(decoded(it.first, it.second)); });
}

landaulet::Entry on_alphabet() {
    using Sought = std::pair<std::unique_ptr<std::string>, char>;
    return bench<Sought>(
        "place_of", "1, constant_time: sought",
        [](const landaulet::Sizes&) {
            return Sought{std::make_unique<std::string>("abcdefghijklmnopqrstuvwxyz0123456789+/"), 'q'};
        },
        [](Sought& it) { landaulet::black_box(place_of(*it.first, it.second)); });
}

}  // namespace

int main(int argc, char** argv) {
    static constexpr const char* kScores = "n, constant_time: scores";
    landaulet::Suite suite;
    suite.with(on_keys("same_key", same_key))
        .with(on_keys("same_key_in_all", same_key_in_all))
        .with(on_alphabet())
        .with(on_swapped("swap_if", "n, constant_time: bit", swap_if))
        .with(on_swapped("swap_if_asked", "1, constant_time: bit", swap_if_asked))
        .with(on_scores("in_order", "n * log(n), constant_time: scores",
                        [](Limbs& scores) {
                            auto copy = scores;
                            in_order(copy);
                            landaulet::black_box(copy.front());
                        }))
        .with(on_scores("total", kScores, [](Limbs& it) { landaulet::black_box(total(it)); }))
        .with(on_scores("greatest", kScores,
                        [](Limbs& it) { landaulet::black_box(greatest(it)); }))
        .with(on_codes())
        .with(on_account("opens", [](const Account& it, auto typed) { return it.opens(typed); }))
        .with(on_account("opens_at_once",
                         [](const Account& it, auto typed) { return it.opens_at_once(typed); }))
        .with(on_rows("rich", [](const auto& rows) { return rich(rows, 250); }))
        .with(on_rows("paid", paid));
    return suite.main(argc, argv);
}
