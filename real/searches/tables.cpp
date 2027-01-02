// Tables in C++ in which a number is its own hash, as that of GCC's library and robin_map.

#include "landaulet.hpp"

#include <tsl/robin_set.h>

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <unordered_set>
#include <vector>

namespace {

using Numbers = std::vector<int>;

Numbers numbers(const landaulet::Sizes& sizes) {
    Numbers all(sizes.count("n"));
    auto state = static_cast<std::uint32_t>(all.size());
    for (auto& number : all) {
        state = state * 1664525U + 1013904223U;
        number = static_cast<int>(state >> 12U);
    }
    return all;
}

template <typename Work>
landaulet::Entry bench(const char* name, const char* cost, Work work) {
    return landaulet::Bench<Numbers>(landaulet::Declared(name, cost),
                                     landaulet::Points::doubling("n", 16, 512), numbers)
        .rounds(8)
        .run(work);
}

template <typename Set>
std::size_t different(const Numbers& all) {
    Set set;
    for (const auto number : all) {
        set.insert(number);
    }
    return set.size();
}

}  // namespace

int main(int argc, char** argv) {
    landaulet::Suite suite;
    suite
        .with(bench("std::unordered_set", "n",
                    [](Numbers& all) {
                        landaulet::black_box(different<std::unordered_set<int>>(all));
                    }))
        .with(bench("tsl::robin_set", "n",
                    [](Numbers& all) {
                        landaulet::black_box(different<tsl::robin_set<int>>(all));
                    }))
        .with(bench("std::sort", "n * log(n)",
                    [](Numbers& all) {
                        auto sorted = all;
                        std::sort(sorted.begin(), sorted.end());
                        landaulet::black_box(sorted.front());
                    }))
        .with(bench("std::stable_sort", "n * log(n)", [](Numbers& all) {
            auto sorted = all;
            std::stable_sort(sorted.begin(), sorted.end());
            landaulet::black_box(sorted.front());
        }));
    return suite.main(argc, argv);
}
