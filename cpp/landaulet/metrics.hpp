// Thread-local domain metric recorder for the C++17 landaulet driver.

#pragma once

#include "protocol.hpp"

#include <cstdint>
#include <map>
#include <memory>
#include <ostream>
#include <set>
#include <string>
#include <tuple>
#include <type_traits>
#include <utility>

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

/// The states of the current call: a `std::set<Key>` for each type of key, by the address of
/// `key_type<Key>`.
inline std::map<const void*, std::shared_ptr<void>>& states() {
    thread_local std::map<const void*, std::shared_ptr<void>> known;
    return known;
}

template <class Key>
inline const char key_type = 0;

/// Whether the key was not there yet.
template <class Key>
bool insert_state(Key key) {
    auto& of_type = states()[&key_type<Key>];
    if (!of_type) {
        of_type = std::make_shared<std::set<Key>>();
    }
    return static_cast<std::set<Key>*>(of_type.get())->insert(std::move(key)).second;
}

/// Starts the next call without any states.
inline void forget_states() {
    if (active_metrics_slot() != nullptr) {
        states().clear();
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
/// `landaulet measure --backend driver` sets how often that happens (`calls`) against how many
/// different states there are (`states`), and says so where the same is solved again and again. Say
/// it first thing in the call, before a result kept is looked up. Leave out of the key what does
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
    if (detail::insert_state(std::tuple<Part...>(key...))) {
        record("states", 1);
    }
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
