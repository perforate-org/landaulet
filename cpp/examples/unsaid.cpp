// Recursions that say nothing of what they do: landaulet finds out what they solve again and what
// they search in vain, and a list that is searched from end to end each time.
//
//     g++ -std=c++17 -O2 -g -Icpp cpp/examples/unsaid.cpp -o /tmp/unsaid
//     landaulet measure -- /tmp/unsaid

#include "landaulet.hpp"

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <map>
#include <utility>
#include <vector>

namespace {

std::uint64_t fibonacci(std::uint64_t n) {
    return n < 2 ? n : fibonacci(n - 1) + fibonacci(n - 2);
}

std::uint64_t price(std::size_t length) { return 1 + length * length * 31 % 101; }

/// The most that a rod sells for, cut up.
std::uint64_t cut(std::size_t left, std::map<std::size_t, std::uint64_t>& kept) {
    const auto known = kept.find(left);
    if (known != kept.end()) {
        return known->second;
    }
    std::uint64_t best = 0;
    for (std::size_t first = 1; first <= left; ++first) {
        best = std::max(best, price(first) + cut(left - first, kept));
    }
    kept.emplace(left, best);
    return best;
}

using Cuts = std::vector<std::size_t>;

/// The same, but the cuts so far are part of what a result is kept under.
std::uint64_t cut_with_a_wrong_key(std::size_t left, Cuts& cuts,
                                   std::map<std::pair<std::size_t, Cuts>, std::uint64_t>& kept) {
    const auto known = kept.find({left, cuts});
    if (known != kept.end()) {
        return known->second;
    }
    std::uint64_t best = 0;
    for (std::size_t first = 1; first <= left; ++first) {
        cuts.push_back(first);
        best = std::max(best, price(first) + cut_with_a_wrong_key(left - first, cuts, kept));
        cuts.pop_back();
    }
    kept.emplace(std::make_pair(left, cuts), best);
    return best;
}

/// Whether some of the steps add up to what is left, found by trying all.
bool reach(const std::vector<int>& steps, std::size_t at, int left) {
    if (at == steps.size()) {
        return left == 0;
    }
    return reach(steps, at + 1, left - steps[at]) || reach(steps, at + 1, left);
}

/// Whether the number is among them, found by looking at one after the other.
[[gnu::noinline]] bool among(const std::vector<int>& all, int wanted) {
    return std::find(all.begin(), all.end(), wanted) != all.end();
}

landaulet::Points every(std::size_t from, std::size_t to, std::size_t step) {
    std::vector<landaulet::Sizes> points;
    for (std::size_t n = from; n <= to; n += step) {
        landaulet::Sizes sizes;
        sizes.set("n", static_cast<double>(n));
        points.push_back(sizes);
    }
    return landaulet::Points(points);
}

landaulet::Bench<std::size_t> on(const char* name, const char* cost, landaulet::Points points) {
    return landaulet::Bench<std::size_t>(landaulet::Declared(name, cost), std::move(points),
                                         [](const auto& sizes) { return sizes.count("n"); });
}

} // namespace

int main(int argc, char** argv) {
    landaulet::Suite suite;
    suite
        .with(on("fibonacci", "1.618^n", every(6, 20, 2)).rounds(1).run([](auto& n) {
            landaulet::black_box(fibonacci(n));
        }))
        .with(on("cut", "n^2", every(8, 40, 4)).rounds(1).run([](auto& n) {
            std::map<std::size_t, std::uint64_t> kept;
            landaulet::black_box(cut(n, kept));
        }))
        .with(on("cut_with_a_wrong_key", "n * 2^n", every(4, 11, 1)).rounds(1).run([](auto& n) {
            Cuts cuts;
            std::map<std::pair<std::size_t, Cuts>, std::uint64_t> kept;
            landaulet::black_box(cut_with_a_wrong_key(n, cuts, kept));
        }))
        .with(on("reach", "2^n", every(4, 12, 1)).rounds(1).run([](auto& n) {
            // Only the last step fits.
            std::vector<int> steps(n, 2);
            steps.push_back(1);
            landaulet::black_box(reach(steps, 0, 1));
        }))
        .with(on("search_each", "n^2", every(32, 256, 32)).rounds(1).run([](auto& n) {
            std::vector<int> all;
            for (std::size_t at = 0; at < n; ++at) {
                all.push_back(static_cast<int>(at * 2));
            }
            for (const int number : all) {
                landaulet::black_box(among(all, number + 1));
            }
        }));
    return suite.main(argc, argv);
}
