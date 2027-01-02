// More functions that cost more than they declare on some inputs, or never do, written once the search
// was right about all in `adversaries.cpp`. What it found the first time is in
// `crates/cli/tests/adversaries.md`.
//
//     g++ -std=c++17 -O2 -g -Icpp cpp/examples/adversaries_more.cpp -o /tmp/adversaries_more
//     landaulet measure --search -- /tmp/adversaries_more

#include "landaulet.hpp"

#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <deque>
#include <map>
#include <memory>
#include <numeric>
#include <random>
#include <string>
#include <unordered_set>
#include <utility>
#include <vector>

namespace {

using Random = std::mt19937;

/// So many of what is drawn.
template <typename Draw>
auto many(const landaulet::Sizes& sizes, Draw draw) {
    Random random(static_cast<unsigned>(sizes.count("n")));
    std::vector<decltype(draw(random))> all(sizes.count("n"));
    std::generate(all.begin(), all.end(), [&] { return draw(random); });
    return all;
}

template <typename S, typename Build, typename Work>
landaulet::Entry bench(const char* name, const char* cost, Build build, Work work) {
    return landaulet::Bench<S>(landaulet::Declared(name, cost),
                               landaulet::Points::doubling("n", 16, 256), build)
        .rounds(4)
        .run(work);
}

int any(Random& random) { return static_cast<int>(random() % 100000); }

template <typename Work>
landaulet::Entry on_ints(const char* name, const char* cost, Work work) {
    return bench<std::vector<int>>(
        name, cost, [](const landaulet::Sizes& sizes) { return many(sizes, any); },
        [work](const std::vector<int>& values) { landaulet::black_box(work(values)); });
}

struct Node {
    int key;
    std::unique_ptr<Node> left;
    std::unique_ptr<Node> right;
};

std::size_t grow(const std::vector<int>& values) {
    std::unique_ptr<Node> root;
    std::size_t depth = 0;
    for (const auto value : values) {
        auto* place = &root;
        std::size_t deep = 0;
        while (*place) {
            place = value < (*place)->key ? &(*place)->left : &(*place)->right;
            ++deep;
        }
        *place = std::make_unique<Node>(Node{value, nullptr, nullptr});
        depth = std::max(depth, deep);
    }
    return depth;
}

/// How many sit in each of as many boxes as there are numbers, each box put in order by itself.
int by_boxes(const std::vector<int>& values) {
    const auto [least, most] = std::minmax_element(values.begin(), values.end());
    const auto wide = (*most - *least) / static_cast<int>(values.size()) + 1;
    std::vector<std::vector<int>> boxes(values.size());
    for (const auto value : values) {
        auto& box = boxes[static_cast<std::size_t>((value - *least) / wide)];
        box.insert(std::upper_bound(box.begin(), box.end(), value), value);
        for (std::size_t at = 1; at < box.size(); ++at) {
            landaulet::black_box(box[at - 1] <= box[at]);
        }
    }
    return boxes.front().front();
}

int nth(const std::vector<int>& values) {
    auto copy = values;
    const auto middle = copy.begin() + static_cast<std::ptrdiff_t>(copy.size() / 2);
    std::nth_element(copy.begin(), middle, copy.end());
    return *middle;
}

std::size_t in_map(const std::vector<int>& values) {
    std::map<int, int> counts;
    for (const auto value : values) {
        ++counts[value];
    }
    return counts.size();
}

/// The greatest of each eight in a row.
int windows(const std::vector<int>& values) {
    std::deque<std::size_t> open;
    int sum = 0;
    for (std::size_t at = 0; at < values.size(); ++at) {
        while (!open.empty() && values[open.back()] <= values[at]) {
            open.pop_back();
        }
        open.push_back(at);
        if (open.front() + 8 <= at) {
            open.pop_front();
        }
        sum ^= values[open.front()];
    }
    return sum;
}

using Point = std::pair<double, double>;

/// Parts the points by how far to the right they are, around the first of them.
double sorted_points(std::vector<Point> points) {
    std::vector<std::pair<std::size_t, std::size_t>> open{{0, points.size()}};
    while (!open.empty()) {
        const auto [from, to] = open.back();
        open.pop_back();
        if (to - from < 2) {
            continue;
        }
        const auto begin = points.begin() + static_cast<std::ptrdiff_t>(from);
        const auto end = points.begin() + static_cast<std::ptrdiff_t>(to);
        const auto pivot = begin->first;
        const auto half = std::partition(begin + 1, end,
                                         [pivot](const Point& it) { return it.first < pivot; });
        std::iter_swap(begin, half - 1);
        const auto place = static_cast<std::size_t>(half - points.begin());
        open.emplace_back(from, place - 1);
        open.emplace_back(place, to);
    }
    return points.front().second;
}

/// The greatest number of points on a line from the left to the right, by halves.
std::size_t rising(const std::vector<Point>& points) {
    std::vector<double> ends;
    for (const auto& point : points) {
        const auto place = std::lower_bound(ends.begin(), ends.end(), point.second);
        if (place == ends.end()) {
            ends.push_back(point.second);
        } else {
            *place = point.second;
        }
    }
    return ends.size();
}

/// How long the longest text is that the text both begins and ends with, tried from the longest on.
std::size_t border(const std::string& text) {
    for (auto length = text.size() - 1; length > 0; --length) {
        std::size_t at = 0;
        while (at < length && text[at] == text[text.size() - length + at]) {
            ++at;
        }
        if (at == length) {
            return length;
        }
    }
    return 0;
}

/// The same by what is known of its beginnings.
std::size_t border_by_table(const std::string& text) {
    std::vector<std::size_t> lengths(text.size());
    for (std::size_t at = 1; at < text.size(); ++at) {
        auto length = lengths[at - 1];
        while (length > 0 && text[length] != text[at]) {
            length = lengths[length - 1];
        }
        lengths[at] = length + (text[length] == text[at] ? 1 : 0);
    }
    return lengths.back();
}

/// Draughts of a game, as a class keeps them.
class Board {
public:
    explicit Board(std::vector<std::array<std::uint8_t, 2>> moves) : moves_(std::move(moves)) {}

    /// How many squares were visited, each looked for among those that were.
    std::size_t visited() const {
        std::vector<std::array<std::uint8_t, 2>> seen;
        for (const auto& move : moves_) {
            if (std::find(seen.begin(), seen.end(), move) == seen.end()) {
                seen.push_back(move);
            }
        }
        return seen.size();
    }

    std::size_t visited_by_hash() const {
        std::unordered_set<unsigned> seen;
        for (const auto& move : moves_) {
            seen.insert(move[0] * 256U + move[1]);
        }
        return seen.size();
    }

private:
    std::vector<std::array<std::uint8_t, 2>> moves_;
};

landaulet::Entry on_points(const char* name, const char* cost,
                           double (*work)(std::vector<Point>)) {
    return bench<std::vector<Point>>(
        name, cost,
        [](const landaulet::Sizes& sizes) {
            return many(sizes, [](Random& random) {
                return Point{any(random) / 7.0, any(random) / 7.0};
            });
        },
        [work](const std::vector<Point>& points) { landaulet::black_box(work(points)); });
}

/// Letters, each time in another order: what is done with them depends much on that.
struct Shuffled {
    std::string text;
    std::minstd_rand random;

    void shuffle() {
        for (auto at = text.size() - 1; at > 0; --at) {
            std::swap(text[at], text[random() % (at + 1)]);
        }
    }
};

landaulet::Entry on_text(const char* name, std::size_t (*work)(const std::string&)) {
    const auto build = [](const landaulet::Sizes& sizes) {
        const auto all = many(sizes, [](Random& random) { return "acgt"[random() % 4]; });
        return Shuffled{std::string(all.begin(), all.end()), std::minstd_rand(1)};
    };
    return landaulet::Bench<Shuffled>(landaulet::Declared(name, "n"),
                                      landaulet::Points::doubling("n", 16, 256), build)
        .rounds(64)
        .fresh([](Shuffled& it) { it.shuffle(); })
        .run([work](const Shuffled& it) { landaulet::black_box(work(it.text)); });
}

landaulet::Entry on_board(const char* name, std::size_t (Board::*work)() const) {
    return bench<Board>(
        name, "n",
        [](const landaulet::Sizes& sizes) {
            return Board(many(sizes, [](Random& random) {
                return std::array<std::uint8_t, 2>{static_cast<std::uint8_t>(random() % 3),
                                                   static_cast<std::uint8_t>(random() % 2)};
            }));
        },
        [work](const Board& board) { landaulet::black_box((board.*work)()); });
}

landaulet::Entry beaten(landaulet::Entry function) { return function; }
landaulet::Entry holds(landaulet::Entry function) { return function; }

}  // namespace

int main(int argc, char** argv) {
    landaulet::Suite suite;
    suite.with(beaten(on_ints("grow", "n * log(n)", grow)))
        .with(beaten(on_ints("by_boxes", "n", by_boxes)))
        .with(beaten(on_points("sorted_points", "n * log(n)", sorted_points)))
        .with(beaten(on_text("border", border)))
        .with(beaten(on_board("visited", &Board::visited)))
        .with(holds(on_ints("nth", "n * log(n)", nth)))
        .with(holds(on_ints("in_map", "n * log(n)", in_map)))
        .with(holds(on_ints("windows", "n", windows)))
        .with(holds(on_points("rising", "n * log(n)",
                              [](std::vector<Point> it) { return double(rising(it)); })))
        .with(holds(on_text("border_by_table", border_by_table)))
        .with(holds(on_board("visited_by_hash", &Board::visited_by_hash)));
    return suite.main(argc, argv);
}
