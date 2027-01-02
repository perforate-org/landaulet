// Header-only C++17 driver library for landaulet.
//
// Speaks the landaulet driver protocol (`describe`, `run`, `batch`) with zero external
// dependencies. Compile with `-O2 -g` so Callgrind and landaulet's binary-normalized incremental
// cache can identify every function cleanly.

#pragma once

#include "landaulet/input.hpp"
#include "landaulet/lines.hpp"
#include "landaulet/metrics.hpp"
#include "landaulet/protocol.hpp"
#include "landaulet/search.hpp"

#include <cstdint>
#include <functional>
#include <iostream>
#include <map>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>

extern "C" {
#if defined(__GNUC__) || defined(__clang__)
__attribute__((noinline))
#endif
inline void landaulet_batch_boundary() {
#if defined(__GNUC__) || defined(__clang__)
    asm volatile("" ::: "memory");
#endif
}
}

namespace landaulet {

/// Prevents the compiler from optimizing away a value produced by the measured function.
template <typename T>
inline void black_box(const T& value) {
#if defined(__GNUC__) || defined(__clang__)
    asm volatile("" : : "r,m"(value) : "memory");
#else
    volatile auto sink = &value;
    (void)sink;
#endif
}

/// Declared asymptotic cost of a function.
struct Declared {
    std::string name;
    std::string cost;
    std::map<std::string, double> constants;

    Declared(std::string name_in, std::string cost_in,
             std::map<std::string, double> constants_in = {})
        : name(std::move(name_in)),
          cost(std::move(cost_in)),
          constants(std::move(constants_in)) {}
};

/// Specification for amortized `in_a_row` measurement.
struct RowSpec {
    std::string size;
    std::uint32_t calls;
};

/// One run of a function.
struct Request {
    std::string name;
    Case c;
    Part p;
    std::uint32_t rounds;
    Sizes sizes;
    detail::With with;
};

/// Type-erased benchmark entry held by `Suite`.
class Entry {
public:
    struct Runner {
        virtual ~Runner() = default;
        virtual const Declared& declared() const = 0;
        virtual const Points& points() const = 0;
        virtual const Points& worst_points() const = 0;
        virtual std::uint32_t rounds() const = 0;
        virtual const std::optional<RowSpec>& row() const = 0;
        virtual void run(const Request& req) const = 0;
        virtual void run_marked(const Request& req) const = 0;
    };

    explicit Entry(std::unique_ptr<Runner> runner) : runner_(std::move(runner)) {}
    const Runner& runner() const { return *runner_; }

private:
    std::unique_ptr<Runner> runner_;
};

/// Builder for measuring one function on inputs of state type `S`.
template <typename S>
class Bench {
public:
    Bench(Declared declared, Points points, std::function<S(const Sizes&)> build)
        : declared_(std::move(declared)),
          points_(std::move(points)),
          build_(std::move(build)) {}

    Bench& rounds(std::uint32_t count) {
        rounds_ = count;
        return *this;
    }

    Bench& fresh(std::function<void(S&)> fn) {
        fresh_ = std::move(fn);
        return *this;
    }

    Bench& worst(Points points, std::function<S(const Sizes&)> build) {
        worst_points_ = std::move(points);
        worst_build_ = std::move(build);
        return *this;
    }

    Bench& in_a_row(std::string size, std::uint32_t calls, std::function<S()> empty) {
        row_ = RowSpec{std::move(size), calls};
        empty_ = std::move(empty);
        return *this;
    }

    Entry run(std::function<void(S&)> work) {
        return Entry(std::make_unique<Task>(std::move(*this), std::move(work)));
    }

private:
    struct Task final : Entry::Runner {
        Bench bench_;
        std::function<void(S&)> work_;

        Task(Bench&& bench, std::function<void(S&)> work)
            : bench_(std::move(bench)), work_(std::move(work)) {}

        const Declared& declared() const override { return bench_.declared_; }
        const Points& points() const override { return bench_.points_; }
        const Points& worst_points() const override { return bench_.worst_points_; }
        std::uint32_t rounds() const override { return bench_.rounds_; }
        const std::optional<RowSpec>& row() const override { return bench_.row_; }

        S make_state(Case c, const Sizes& sizes) const {
            if (c == Case::Worst && bench_.worst_build_) {
                return bench_.worst_build_(sizes);
            }
            if (c == Case::Amortized && bench_.empty_) {
                return bench_.empty_();
            }
            return bench_.build_(sizes);
        }

        /// `Counting` is known beforehand, so that forgetting states costs nothing under Valgrind.
        template <bool Counting>
        void loop(const Request& req, S& state) const {
            // In one place, as they are read during the run too.
            const auto rounds = req.rounds;
            const auto part = req.p;
            for (std::uint32_t i = 0; i < rounds; ++i) {
                if (bench_.fresh_) {
                    bench_.fresh_(state);
                }
                detail::put(state, req.with);
                if constexpr (Counting) {
                    detail::forget_states();
                }
                if (part == Part::Work) {
                    work_(state);
                }
            }
        }

        void run(const Request& req) const override {
            S state = make_state(req.c, req.sizes);
            if (is_counting()) {
                loop<true>(req, state);
            } else {
                loop<false>(req, state);
            }
        }

        void run_marked(const Request& req) const override {
            S state = make_state(req.c, req.sizes);
            if (req.with) {
                detail::tidy_up();
            }
            landaulet_batch_boundary();
            loop<false>(req, state);
            landaulet_batch_boundary();
        }
    };

    Declared declared_;
    Points points_;
    Points worst_points_;
    std::uint32_t rounds_ = 128;
    std::optional<RowSpec> row_;
    std::function<S(const Sizes&)> build_;
    std::function<S(const Sizes&)> worst_build_;
    std::function<S()> empty_;
    std::function<void(S&)> fresh_;
};

/// A collection of functions that answers `describe`, `run`, and `batch`.
class Suite {
public:
    Suite& with(Entry entry) {
        entries_.push_back(std::move(entry));
        return *this;
    }

    void describe(std::ostream& out) const {
        out << "{\"language\":\"cpp\",\"functions\":[";
        bool first = true;
        for (const auto& entry : entries_) {
            if (!first) out << ',';
            first = false;
            write_entry(out, entry.runner());
        }
        out << "],\"batch_marker\":\"*landaulet_batch_boundary*\",\"input_marker\":\"landaulet_input\","
               "\"counter\":\"driver\"}\n";
    }

    void answer(const std::vector<std::string>& args, std::ostream& out, std::istream& in) const {
        if (args.empty()) {
            throw std::runtime_error("usage: describe | run ... | count ... | batch");
        }
        if (args[0] == "describe") {
            describe(out);
            return;
        }
        if (args[0] == "run") {
            run_one(parse_run_args(args, 1), false);
            return;
        }
        if (args[0] == "count") {
            count_one(parse_run_args(args, 1), out);
            return;
        }
        if (args[0] == "batch") {
            run_batch(in);
            return;
        }
        throw std::runtime_error("unknown command: " + args[0]);
    }

    int main(int argc, char** argv) const {
        std::vector<std::string> args;
        for (int i = 1; i < argc; ++i) {
            args.emplace_back(argv[i]);
        }
        try {
            detail::LinesOfInput lines;
            std::istream in(&lines);
            answer(args, std::cout, in);
            return 0;
        } catch (const std::exception& ex) {
            std::cerr << "landaulet: " << ex.what() << '\n';
            return 1;
        }
    }

private:
    static void write_entry(std::ostream& out, const Entry::Runner& r) {
        out << "{\"name\":";
        detail::write_json_string(out, r.declared().name);
        out << ",\"cost\":";
        detail::write_json_string(out, r.declared().cost);
        if (!r.declared().constants.empty()) {
            out << ",\"constants\":";
            detail::write_sizes_map(out, r.declared().constants);
        }
        out << ",\"rounds\":" << r.rounds() << ",\"points\":";
        detail::write_points_array(out, r.points());
        if (!r.worst_points().empty()) {
            out << ",\"worst_points\":";
            detail::write_points_array(out, r.worst_points());
        }
        if (r.row().has_value()) {
            out << ",\"row\":{\"size\":";
            detail::write_json_string(out, r.row()->size);
            out << ",\"calls\":" << r.row()->calls << '}';
        }
        out << '}';
    }

    static Request parse_run_args(const std::vector<std::string>& args, std::size_t offset) {
        if (args.size() < offset + 4) {
            throw std::runtime_error("run requires: <function> <case> <part> <rounds> [sizes...]");
        }
        const bool is_with = args.size() >= offset + 6 && args[args.size() - 2] == "with";
        return Request{
            args[offset],
            detail::parse_case(args[offset + 1]),
            detail::parse_part(args[offset + 2]),
            static_cast<std::uint32_t>(std::stoul(args[offset + 3])),
            detail::parse_sizes(args, offset + 4, args.size() - (is_with ? 2 : 0)),
            is_with ? detail::With(detail::PatchReader(args.back()).read()) : std::nullopt,
        };
    }

    const Entry::Runner& find(const std::string& name) const {
        for (const auto& entry : entries_) {
            if (entry.runner().declared().name == name) {
                return entry.runner();
            }
        }
        throw std::runtime_error("unknown function: " + name);
    }

    void run_one(const Request& req, bool marked) const {
        const auto& runner = find(req.name);
        if (marked) {
            runner.run_marked(req);
        } else {
            runner.run(req);
        }
    }

    void count_one(const Request& req, std::ostream& out) const {
        detail::MetricScope scope;
        run_one(req, false);
        auto& metrics = scope.metrics();
        std::uint64_t instructions = req.p == Part::Work ? req.rounds : 0;
        const auto it = metrics.find("instructions");
        if (it != metrics.end()) {
            instructions = it->second;
            metrics.erase(it);
        }
        detail::write_counted_json(out, instructions, metrics);
    }

    void run_batch(std::istream& in) const {
        // All that was read is kept until the end. Small gaps in memory would be filled in turn, so
        // that the same input lay elsewhere each time.
        std::vector<std::vector<std::string>> read;
        std::vector<Request> requests;
        std::string line;
        while (std::getline(in, line)) {
            if (line.empty()) continue;
            read.push_back(detail::parse_json_string_array(line));
            const auto& tokens = read.back();
            if (tokens.empty() || tokens[0] != "run") {
                throw std::runtime_error("batch line must start with \"run\"");
            }
            requests.push_back(parse_run_args(tokens, 1));
        }
        for (const auto& req : requests) {
            run_one(req, true);
        }
    }

    std::vector<Entry> entries_;
};

}  // namespace landaulet
