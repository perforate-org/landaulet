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

}  // namespace

int main() {
    test_points_doubling_and_product();
    test_describe_run_and_batch();
    std::cout << "cpp driver tests passed\n";
    return 0;
}
