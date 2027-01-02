#include "landaulet.hpp"

#include <cassert>
#include <iostream>
#include <sstream>
#include <string>
#include <vector>

namespace {

void test_points_doubling_and_product() {
    const auto xs = landaulet::Points::doubling("n", 4, 16);
    assert(xs.points().size() == 3);
    assert(xs.points()[0].count("n") == 4);
    assert(xs.points()[2].count("n") == 16);

    const auto ys = landaulet::Points::doubling("m", 2, 4);
    const auto grid = landaulet::Points::product(xs, ys);
    assert(grid.points().size() == 6);
    assert(grid.points()[0].count("n") == 4);
    assert(grid.points()[0].count("m") == 2);
    assert(grid.points()[5].count("n") == 16);
    assert(grid.points()[5].count("m") == 4);
}

void test_describe_run_and_batch() {
    std::size_t fresh_calls = 0;
    std::size_t work_calls = 0;

    landaulet::Suite suite;
    suite.with(
        landaulet::Bench<std::size_t>(
            landaulet::Declared("demo", "n", {{"K", 8.0}}),
            landaulet::Points::doubling("n", 8, 16),
            [](const landaulet::Sizes& s) { return s.count("n"); })
            .rounds(4)
            .fresh([&fresh_calls](std::size_t&) { ++fresh_calls; })
            .run([&work_calls](std::size_t& n) {
                work_calls += n;
                landaulet::record("message_bytes", static_cast<std::uint64_t>(n) * 4);
                landaulet::black_box(work_calls);
            }));

    std::ostringstream out;
    std::istringstream empty_in;
    suite.answer({"describe"}, out, empty_in);
    const std::string json = out.str();
    assert(json.find("\"language\":\"cpp\"") != std::string::npos);
    assert(json.find("\"name\":\"demo\"") != std::string::npos);
    assert(json.find("\"cost\":\"n\"") != std::string::npos);
    assert(json.find("\"K\":8") != std::string::npos);
    assert(json.find("\"batch_marker\":\"*landaulet_batch_boundary*\"") != std::string::npos);
    assert(json.find("\"input_marker\":\"landaulet_input\"") != std::string::npos);
    assert(json.find("\"counter\":\"driver\"") != std::string::npos);

    suite.answer({"run", "demo", "average", "fresh", "3", "n=8"}, out, empty_in);
    assert(fresh_calls == 3);
    assert(work_calls == 0);

    suite.answer({"run", "demo", "average", "work", "2", "n=16"}, out, empty_in);
    assert(fresh_calls == 5);
    assert(work_calls == 32);

    std::ostringstream count_out;
    suite.answer({"count", "demo", "average", "work", "3", "n=8"}, count_out, empty_in);
    assert(count_out.str() == "{\"instructions\":3,\"metrics\":{\"message_bytes\":96}}\n");

    std::istringstream batch_in(
        "[\"run\",\"demo\",\"average\",\"fresh\",\"2\",\"n=8\"]\n"
        "[\"run\",\"demo\",\"average\",\"work\",\"3\",\"n=8\"]\n");
    suite.answer({"batch"}, out, batch_in);
    assert(fresh_calls == 13);
    assert(work_calls == 80);
}

std::uint64_t fibonacci(std::uint64_t n) {
    landaulet::state(n);
    return n < 2 ? n : fibonacci(n - 1) + fibonacci(n - 2);
}

void test_states_are_counted_for_each_call_by_itself() {
    landaulet::Suite suite;
    suite.with(landaulet::Bench<std::uint64_t>(
                   landaulet::Declared("fibonacci", "1, states: n"),
                   landaulet::Points::doubling("n", 5, 5),
                   [](const landaulet::Sizes& s) { return s.count("n"); })
                   .fresh([](std::uint64_t&) { landaulet::state(std::string("readied"), 0); })
                   .run([](std::uint64_t& n) {
                       auto found = fibonacci(n);
                       landaulet::black_box(found);
                       // Another type of key is another state.
                       landaulet::state(static_cast<int>(n));
                   }));
    const auto count = [&suite](const std::string& part) {
        std::ostringstream out;
        std::istringstream in;
        suite.answer({"count", "fibonacci", "average", part, "2", "n=5"}, out, in);
        return out.str();
    };
    assert(count("work") == "{\"instructions\":2,\"metrics\":{\"calls\":34,\"solved\":34,\"states\":16}}\n");
    assert(count("fresh") == "{\"instructions\":0,\"metrics\":{\"calls\":2,\"solved\":2,\"states\":2}}\n");
}

std::uint64_t rods(std::uint64_t length, std::vector<std::uint64_t>& kept) {
    landaulet::state(length);
    if (kept[length] == 0) {
        std::uint64_t found = 1;
        for (std::uint64_t rest = 0; rest < length; ++rest) {
            found += rods(rest, kept);
        }
        kept[length] = found;
    }
    return kept[length];
}

void test_a_result_looked_up_is_not_solved_again() {
    landaulet::Suite suite;
    suite.with(landaulet::Bench<std::uint64_t>(
                   landaulet::Declared("rods", "1"),
                   landaulet::Points::doubling("n", 6, 6),
                   [](const landaulet::Sizes& s) { return s.count("n"); })
                   .run([](std::uint64_t& n) {
                       std::vector<std::uint64_t> kept(n + 1);
                       auto found = rods(n, kept);
                       landaulet::black_box(found);
                   }));
    std::ostringstream out;
    std::istringstream in;
    suite.answer({"count", "rods", "average", "work", "2", "n=6"}, out, in);
    // Length 0 asks for none, and is solved each of the 6 times; the 6 others once.
    assert(out.str().find("{\"calls\":44,\"solved\":24,\"states\":14}") != std::string::npos);
}

/// Goes through a binary tree of which only the sixth leaf is a result.
void search(std::uint64_t depth, std::uint64_t at) {
    landaulet::Node node;
    if (depth > 0) {
        search(depth - 1, 2 * at);
        search(depth - 1, 2 * at + 1);
    } else if (at == 5) {
        landaulet::useful();
    }
}

void test_nodes_on_the_way_to_a_result_are_live() {
    landaulet::Suite suite;
    suite.with(landaulet::Bench<std::uint64_t>(
                   landaulet::Declared("search", "1, nodes: 2^n"),
                   landaulet::Points::doubling("n", 3, 3),
                   [](const landaulet::Sizes& s) { return s.count("n"); })
                   .run([](std::uint64_t& n) { search(n, 0); }));
    std::ostringstream out;
    std::istringstream in;
    suite.answer({"count", "search", "average", "work", "2", "n=3"}, out, in);
    assert(out.str() == "{\"instructions\":2,\"metrics\":{\"live\":8,\"nodes\":30}}\n");
}

}  // namespace

void test_other_bytes_are_put_into_the_input() {
    using Shorts = std::vector<std::uint16_t>;
    std::uint64_t seen = 0;
    landaulet::Suite suite;
    suite.with(landaulet::Bench<Shorts>(
                   landaulet::Declared("see", "n"), landaulet::Points::doubling("n", 3, 3),
                   [](const landaulet::Sizes& s) { return Shorts(s.count("n")); })
                   .run([&seen](const Shorts& values) {
                       for (const auto value : values) {
                           seen = seen * 10 + value;
                       }
                   }));
    std::ostringstream out;
    std::istringstream in;
    suite.answer({"run", "see", "average", "work", "1", "n=3", "with",
                  "[[[0,0],\"01000200\"],[[0,4],\"0300\"]]"},
                 out, in);
    assert(seen == 123);

    const std::string head = R"(["run","see","average","work","1","n=3","with",)";
    std::istringstream batch_in(head + R"("[]"])" + "\n" + head + R"("[[[0,2],\"0400\"]]"])" + "\n");
    seen = 7;
    suite.answer({"batch"}, out, batch_in);
    assert(seen == 7000040);
}

int main() {
    test_other_bytes_are_put_into_the_input();
    test_nodes_on_the_way_to_a_result_are_live();
    test_states_are_counted_for_each_call_by_itself();
    test_a_result_looked_up_is_not_solved_again();
    test_points_doubling_and_product();
    test_describe_run_and_batch();
    std::cout << "cpp driver tests passed\n";
    return 0;
}
