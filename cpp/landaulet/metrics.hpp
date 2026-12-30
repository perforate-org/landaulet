// Thread-local domain metric recorder for the C++17 landaulet driver.

#pragma once

#include "protocol.hpp"

#include <cstdint>
#include <map>
#include <memory>
#include <ostream>
#include <string>
#include <tuple>
#include <type_traits>
#include <utility>
#include <vector>

namespace landaulet {

namespace detail {

inline std::map<std::string, std::uint64_t>*& active_metrics_slot() {
    thread_local std::map<std::string, std::uint64_t>* slot = nullptr;
    return slot;
}

inline void forget_states();

class MetricScope {
public:
    MetricScope() : previous_(active_metrics_slot()) { active_metrics_slot() = &metrics_; }
    ~MetricScope() {
        forget_states();
        active_metrics_slot() = previous_;
    }

    MetricScope(const MetricScope&) = delete;
    MetricScope& operator=(const MetricScope&) = delete;

    std::map<std::string, std::uint64_t>& metrics() { return metrics_; }

private:
    std::map<std::string, std::uint64_t> metrics_;
    std::map<std::string, std::uint64_t>* previous_;
};

/// The states of the current call: a `std::map<Key, bool>` for each type of key, by the address of
/// `key_type<Key>`. It says whether the state asked for another in any of its calls: one that then
/// asks for none only looked its result up.
inline std::map<const void*, std::shared_ptr<void>>& states() {
    thread_local std::map<const void*, std::shared_ptr<void>> known;
    return known;
}

/// A call for a state.
struct StateCall {
    /// Whether the state asked for another.
    bool* asks;
    /// Where on the stack it is. What it calls is further down.
    std::uintptr_t at;
    /// Whether it is counted as one that solves the state.
    bool is_solved;
};

/// The calls that the function is in, the innermost last.
inline std::vector<StateCall>& state_calls() {
    thread_local std::vector<StateCall> calls;
    return calls;
}

template <class Key>
inline const char key_type = 0;

/// Whether the state of a key asked for another, and whether the key was not there yet.
template <class Key>
std::pair<bool*, bool> find_state(Key key) {
    auto& of_type = states()[&key_type<Key>];
    if (!of_type) {
        of_type = std::make_shared<std::map<Key, bool>>();
    }
    auto* known = static_cast<std::map<Key, bool>*>(of_type.get());
    const auto [found, is_new] = known->try_emplace(std::move(key), false);
    return {&found->second, is_new};
}

/// Goes into a call for a state. Returns how many more calls than before solve theirs.
inline std::uint64_t enter_state(bool* asks, std::uintptr_t at) {
    auto& calls = state_calls();
    // The stack grows down on all that this runs on: those no higher have ended.
    while (!calls.empty() && calls.back().at <= at) {
        calls.pop_back();
    }
    std::uint64_t solved = 0;
    if (!calls.empty()) {
        solved += calls.back().is_solved ? 0 : 1;
        calls.back().is_solved = true;
        *calls.back().asks = true;
    }
    calls.push_back({asks, at, !*asks});
    return solved + (calls.back().is_solved ? 1 : 0);
}

/// Starts the next call without any states.
inline void forget_states() {
    if (active_metrics_slot() != nullptr) {
        states().clear();
        state_calls().clear();
    }
}

inline void write_counted_json(std::ostream& out, std::uint64_t instructions,
                               const std::map<std::string, std::uint64_t>& metrics) {
    out << "{\"instructions\":" << instructions;
    if (!metrics.empty()) {
        out << ",\"metrics\":{";
        bool first = true;
        for (const auto& kv : metrics) {
            if (!first) out << ',';
            first = false;
            write_json_string(out, kv.first);
            out << ':' << kv.second;
        }
        out << '}';
    }
    out << "}\n";
}

}  // namespace detail

/// Returns true while executing inside a `driver count` run (always false under LANDAULET_GHOST).
inline bool is_counting() noexcept {
#ifdef LANDAULET_GHOST
    return false;
#else
    return detail::active_metrics_slot() != nullptr;
#endif
}

/// Records a deterministic domain metric value (e.g. "message_bytes", "queries", "pages_read")
/// for the current `driver count` run. Compiled away under `-DLANDAULET_GHOST`.
inline void record(const std::string& metric, std::uint64_t value) {
#ifdef LANDAULET_GHOST
    (void)metric;
    (void)value;
#else
    if (auto* active = detail::active_metrics_slot()) {
        (*active)[metric] += value;
    }
#endif
}

/// Says that the function got to a state of the problem it solves: what a call of a recursion is
/// given, as `state(i, j)`. The parts of the key are compared with `<`.
///
/// `landaulet measure --backend driver` sets how often a state is solved (`solved`) against how many
/// different ones there are (`states`), and says so where the same is solved again and again. A call
/// that asks for no other state, where the same state did before, has only looked up a result kept
/// and is not one that solves it. All are counted as `calls`.
///
/// Say it first thing in the call, before a result kept is looked up. Leave out of the key what does
/// not change the result. Each call that is measured starts without any states. Compiled away under
/// `-DLANDAULET_GHOST`.
template <class... Part>
void state([[maybe_unused]] const Part&... key) {
#ifndef LANDAULET_GHOST
    static_assert(!(std::is_pointer_v<std::decay_t<Part>> || ...),
                  "a pointer says where something is and not what: give std::string for text");
    if (!is_counting()) {
        return;
    }
    record("calls", 1);
    const auto [asks, is_new] = detail::find_state(std::tuple<Part...>(key...));
    record("states", is_new ? 1 : 0);
    const auto at = reinterpret_cast<std::uintptr_t>(__builtin_frame_address(0));
    record("solved", detail::enter_state(asks, at));
#endif
}

}  // namespace landaulet

#ifdef LANDAULET_GHOST
#define LANDAULET_GHOST_CODE(stmt) ((void)0)
#define LANDAULET_RECORD(metric, value) ((void)0)
#else
#define LANDAULET_GHOST_CODE(stmt)          \
    do {                                    \
        if (::landaulet::is_counting()) {   \
            stmt;                           \
        }                                   \
    } while (0)
#define LANDAULET_RECORD(metric, value) \
    LANDAULET_GHOST_CODE(::landaulet::record((metric), (value)))
#endif
