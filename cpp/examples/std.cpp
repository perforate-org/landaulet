// C++ standard library containers and algorithms, whose costs landaulet brings along:
//
//     g++ -std=c++17 -O2 -g -Icpp cpp/examples/std.cpp -o /tmp/cpp-std
//     landaulet measure --record crates/cli/costs/cpp.json -- /tmp/cpp-std

#include "landaulet.hpp"

#include <algorithm>
#include <cstdint>
#include <deque>
#include <map>
#include <unordered_map>
#include <vector>

namespace {

struct Random {
    std::uint64_t state;

    std::uint64_t next() {
        state += 0x9e3779b97f4a7c15ULL;
        std::uint64_t z = (state ^ (state >> 30)) * 0xbf58476d1ce4e5b9ULL;
        z = (z ^ (z >> 27)) * 0x94d049bb133111ebULL;
        return z ^ (z >> 31);
    }

    std::size_t below(std::size_t limit) { return static_cast<std::size_t>(next() % limit); }
};

template <typename C>
struct State {
    C of;
    std::vector<std::uint64_t> keys;
    std::uint64_t key = 0;
    Random rng{2};

    void present() { key = keys[rng.below(keys.size())]; }
    void absent() { key = rng.next(); }
};

std::vector<std::uint64_t> make_keys(const landaulet::Sizes& sizes) {
    Random rng{1};
    const std::size_t n = sizes.count("n");
    std::vector<std::uint64_t> out;
    out.reserve(n);
    for (std::size_t i = 0; i < n; ++i) {
        out.push_back(rng.next());
    }
    return out;
}

std::vector<std::uint64_t> with_room(const std::vector<std::uint64_t>& keys) {
    std::vector<std::uint64_t> v;
    v.reserve(keys.size() * 2);
    v.insert(v.end(), keys.begin(), keys.end());
    return v;
}

std::vector<std::uint64_t> sorted_keys(const std::vector<std::uint64_t>& keys) {
    auto v = keys;
    std::sort(v.begin(), v.end());
    return v;
}

std::vector<std::uint64_t> heap_keys(const std::vector<std::uint64_t>& keys) {
    auto v = with_room(keys);
    std::make_heap(v.begin(), v.end());
    return v;
}

std::unordered_map<std::uint64_t, std::uint64_t> make_hash_map(
    const std::vector<std::uint64_t>& keys) {
    std::unordered_map<std::uint64_t, std::uint64_t> m;
    m.reserve(keys.size() * 2);
    for (auto k : keys) {
        m.emplace(k, k);
    }
    return m;
}

std::map<std::uint64_t, std::uint64_t> make_tree_map(const std::vector<std::uint64_t>& keys) {
    std::map<std::uint64_t, std::uint64_t> m;
    for (auto k : keys) {
        m.emplace(k, k);
    }
    return m;
}

template <typename C, typename Collect>
landaulet::Bench<State<C>> make_bench(const char* name, const char* cost, landaulet::Points pts,
                                      Collect collect) {
    return landaulet::Bench<State<C>>(
        landaulet::Declared(name, cost), std::move(pts),
        [collect](const landaulet::Sizes& s) {
            auto ks = make_keys(s);
            auto container = collect(ks);
            return State<C>{std::move(container), std::move(ks), 0, Random{2}};
        });
}

void add_sequence_benches(landaulet::Suite& suite) {
    const auto sizes = landaulet::Points::doubling("n", 2048, 131072);
    suite
        .with(make_bench<std::vector<std::uint64_t>>("std::vector::push_back", "1", sizes,
                                                     with_room)
                  .rounds(128)
                  .run([](auto& s) { s.of.push_back(1); }))
        .with(make_bench<std::vector<std::uint64_t>>("std::vector::pop_back", "1", sizes,
                                                     [](const auto& k) { return k; })
                  .rounds(128)
                  .run([](auto& s) { s.of.pop_back(); }))
        .with(make_bench<std::vector<std::uint64_t>>("std::vector::insert", "n", sizes, with_room)
                  .rounds(64)
                  .run([](auto& s) { s.of.insert(s.of.begin() + (s.of.size() / 2), 1); }))
        .with(make_bench<std::vector<std::uint64_t>>("std::vector::erase", "n", sizes,
                                                     [](const auto& k) { return k; })
                  .rounds(64)
                  .run([](auto& s) { s.of.erase(s.of.begin() + (s.of.size() / 2)); }))
        .with(make_bench<std::vector<std::uint64_t>>("std::vector::copy", "n", sizes,
                                                     [](const auto& k) { return k; })
                  .rounds(16)
                  .run([](auto& s) {
                      auto copy = s.of;
                      landaulet::black_box(copy.data());
                  }))
        .with(make_bench<std::deque<std::uint64_t>>(
                  "std::deque::push_back", "1", sizes,
                  [](const auto& k) { return std::deque<std::uint64_t>(k.begin(), k.end()); })
                  .rounds(128)
                  .run([](auto& s) { s.of.push_back(1); }))
        .with(make_bench<std::deque<std::uint64_t>>(
                  "std::deque::pop_front", "1", sizes,
                  [](const auto& k) { return std::deque<std::uint64_t>(k.begin(), k.end()); })
                  .rounds(128)
                  .run([](auto& s) { s.of.pop_front(); }));
}

void add_algorithm_benches(landaulet::Suite& suite) {
    const auto sizes = landaulet::Points::doubling("n", 2048, 131072);
    const auto sort_sizes = landaulet::Points::doubling("n", 1024, 32768);
    auto reshuffle = [](State<std::vector<std::uint64_t>>& s) {
        for (auto& x : s.of) {
            x = s.rng.next();
        }
    };
    suite
        .with(make_bench<std::vector<std::uint64_t>>("std::find", "n", sizes,
                                                     [](const auto& k) { return k; })
                  .fresh([](auto& s) { s.absent(); })
                  .rounds(16)
                  .run([](auto& s) {
                      auto it = std::find(s.of.begin(), s.of.end(), s.key);
                      landaulet::black_box(it != s.of.end());
                  }))
        .with(make_bench<std::vector<std::uint64_t>>("std::binary_search", "log(n)", sizes,
                                                     sorted_keys)
                  .fresh([](auto& s) { s.present(); })
                  .rounds(256)
                  .run([](auto& s) {
                      const bool found = std::binary_search(s.of.begin(), s.of.end(), s.key);
                      landaulet::black_box(found);
                  }))
        .with(make_bench<std::vector<std::uint64_t>>("std::sort", "n * log(n)", sort_sizes,
                                                     [](const auto& k) { return k; })
                  .fresh(reshuffle)
                  .rounds(4)
                  .run([](auto& s) { std::sort(s.of.begin(), s.of.end()); }))
        .with(make_bench<std::vector<std::uint64_t>>("std::stable_sort", "n * log(n)", sort_sizes,
                                                     [](const auto& k) { return k; })
                  .fresh(reshuffle)
                  .rounds(4)
                  .run([](auto& s) { std::stable_sort(s.of.begin(), s.of.end()); }))
        .with(make_bench<std::vector<std::uint64_t>>("std::reverse", "n", sizes,
                                                     [](const auto& k) { return k; })
                  .rounds(16)
                  .run([](auto& s) { std::reverse(s.of.begin(), s.of.end()); }));
}

void add_associative_and_heap_benches(landaulet::Suite& suite) {
    const auto sizes = landaulet::Points::doubling("n", 2048, 131072);
    const auto tree_sizes = landaulet::Points::doubling("n", 4096, 262144);
    suite
        .with(make_bench<std::unordered_map<std::uint64_t, std::uint64_t>>(
                  "std::unordered_map::find", "expected: 1", sizes, make_hash_map)
                  .fresh([](auto& s) { s.present(); })
                  .rounds(256)
                  .run([](auto& s) {
                      auto it = s.of.find(s.key);
                      landaulet::black_box(it != s.of.end());
                  }))
        .with(make_bench<std::unordered_map<std::uint64_t, std::uint64_t>>(
                  "std::unordered_map::insert", "expected: 1", sizes, make_hash_map)
                  .fresh([](auto& s) { s.absent(); })
                  .rounds(256)
                  .run([](auto& s) {
                      auto res = s.of.emplace(s.key, 1);
                      landaulet::black_box(res.second);
                  }))
        .with(make_bench<std::map<std::uint64_t, std::uint64_t>>(
                  "std::map::find", "log(n)", tree_sizes, make_tree_map)
                  .fresh([](auto& s) { s.present(); })
                  .rounds(512)
                  .run([](auto& s) {
                      auto it = s.of.find(s.key);
                      landaulet::black_box(it != s.of.end());
                  }))
        .with(make_bench<std::map<std::uint64_t, std::uint64_t>>(
                  "std::map::insert", "log(n)", tree_sizes, make_tree_map)
                  .fresh([](auto& s) { s.absent(); })
                  .rounds(512)
                  .run([](auto& s) {
                      auto res = s.of.emplace(s.key, 1);
                      landaulet::black_box(res.second);
                  }))
        .with(make_bench<std::vector<std::uint64_t>>("std::push_heap", "log(n)", tree_sizes,
                                                     heap_keys)
                  .rounds(128)
                  .run([](auto& s) {
                      s.of.push_back(UINT64_MAX);
                      std::push_heap(s.of.begin(), s.of.end());
                  }))
        .with(make_bench<std::vector<std::uint64_t>>("std::pop_heap", "log(n)", tree_sizes,
                                                     heap_keys)
                  .rounds(128)
                  .run([](auto& s) {
                      std::pop_heap(s.of.begin(), s.of.end());
                      s.of.pop_back();
                  }));
}

}  // namespace

int main(int argc, char** argv) {
    landaulet::Suite suite;
    add_sequence_benches(suite);
    add_algorithm_benches(suite);
    add_associative_and_heap_benches(suite);
    return suite.main(argc, argv);
}
