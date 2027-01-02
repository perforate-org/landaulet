// Functions that cost more than they declare on some inputs, though not on those that they are
// measured on, and others that never do. `beaten` and `holds` say here which is which, for the test in
// `crates/cli/tests/adversaries.rs`. Landaulet is not told.
//
//     g++ -std=c++17 -O2 -g -Icpp cpp/examples/adversaries.cpp -o /tmp/adversaries
//     landaulet measure --search -- /tmp/adversaries

#include "landaulet.hpp"

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <map>
#include <numeric>
#include <queue>
#include <random>
#include <string>
#include <utility>
#include <vector>

namespace {

using Random = std::mt19937_64;
using Numbers = std::vector<std::uint64_t>;

template <typename Draw>
auto many(const landaulet::Sizes& sizes, Draw draw) {
    Random random(sizes.count("n"));
    std::vector<decltype(draw(random))> all;
    for (std::size_t at = 0; at < sizes.count("n"); ++at) {
        all.push_back(draw(random));
    }
    return all;
}

template <typename S, typename Build, typename Work>
landaulet::Entry bench(const char* name, const char* cost, Build build, Work work) {
    return landaulet::Bench<S>(landaulet::Declared(name, cost),
                               landaulet::Points::doubling("n", 16, 256), build)
        .rounds(4)
        .run(work);
}

/// On numbers in no order, of which the function gets a copy.
template <typename Work>
landaulet::Entry on_numbers(const char* name, const char* cost, Work work) {
    const auto build = [](const landaulet::Sizes& sizes) {
        return many(sizes, [](Random& random) { return random() % (1U << 20U); });
    };
    return bench<Numbers>(name, cost, build, [work](Numbers& numbers) {
        auto copy = numbers;
        landaulet::black_box(work(copy));
    });
}

std::uint64_t quicksort(Numbers& values) {
    std::vector<std::pair<std::size_t, std::size_t>> open{{0, values.size()}};
    while (!open.empty()) {
        const auto [from, to] = open.back();
        open.pop_back();
        if (to - from < 2) {
            continue;
        }
        const auto pivot = values[from];
        auto place = from;
        for (auto at = from + 1; at < to; ++at) {
            if (values[at] < pivot) {
                std::swap(values[++place], values[at]);
            }
        }
        std::swap(values[from], values[place]);
        open.emplace_back(from, place);
        open.emplace_back(place + 1, to);
    }
    return values.front();
}

std::uint64_t insertion_sort(Numbers& values) {
    for (auto end = values.begin(); end != values.end(); ++end) {
        for (auto at = end; at != values.begin() && *(at - 1) > *at; --at) {
            std::iter_swap(at - 1, at);
        }
    }
    return values.front();
}

std::uint64_t sort(Numbers& values) {
    std::stable_sort(values.begin(), values.end());
    return values.front();
}

std::uint64_t by_heap(Numbers& values) {
    std::priority_queue<std::uint64_t> heap(values.begin(), values.end());
    while (heap.size() > 1) {
        heap.pop();
    }
    return heap.top();
}

/// How long the longest run of equal letters is, each counted anew from every start.
std::size_t runs(const std::string& text) {
    std::size_t longest = 0;
    for (std::size_t from = 0; from < text.size(); ++from) {
        auto to = from;
        while (to < text.size() && text[to] == text[from]) {
            ++to;
        }
        longest = std::max(longest, to - from);
    }
    return longest;
}

struct Span {
    std::uint32_t from;
    std::uint32_t to;
};

/// How many pairs of spans overlap, looked for among those still open.
std::size_t overlaps(std::vector<Span> spans) {
    std::sort(spans.begin(), spans.end(),
              [](const Span& a, const Span& b) { return a.from < b.from; });
    std::vector<Span> open;
    std::size_t count = 0;
    for (const auto& span : spans) {
        const auto is_over = [&span](const Span& it) { return it.to <= span.from; };
        open.erase(std::remove_if(open.begin(), open.end(), is_over), open.end());
        count += open.size();
        open.push_back(span);
    }
    return count;
}

landaulet::Entry on_spans(const char* name, const char* cost) {
    const auto build = [](const landaulet::Sizes& sizes) {
        return many(sizes, [](Random& random) {
            const auto from = static_cast<std::uint32_t>(random() % (1U << 20U));
            return Span{from, from + 1000};
        });
    };
    return bench<std::vector<Span>>(name, cost, build, [](std::vector<Span>& spans) {
        landaulet::black_box(overlaps(spans));
    });
}

landaulet::Entry on_text(const char* name, const char* cost) {
    const auto build = [](const landaulet::Sizes& sizes) {
        const auto letters = many(sizes, [](Random& random) { return "abcd"[random() % 4]; });
        return std::string(letters.begin(), letters.end());
    };
    return bench<std::string>(name, cost, build,
                              [](std::string& text) { landaulet::black_box(runs(text)); });
}

landaulet::Entry beaten(landaulet::Entry function) { return function; }
landaulet::Entry holds(landaulet::Entry function) { return function; }

}  // namespace

int main(int argc, char** argv) {
    landaulet::Suite suite;
    suite.with(beaten(on_numbers("quicksort", "n * log(n)", quicksort)))
        .with(beaten(on_text("runs", "n")))
        .with(beaten(on_spans("overlaps", "n * log(n)")))
        .with(holds(on_numbers("insertion_sort", "n^2", insertion_sort)))
        .with(holds(on_numbers("sort", "n * log(n)", sort)))
        .with(holds(on_numbers("by_heap", "n * log(n)", by_heap)));
    return suite.main(argc, argv);
}
