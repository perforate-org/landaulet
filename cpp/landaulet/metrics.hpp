// Thread-local domain metric recorder for the C++17 landaulet driver.

#pragma once

#include "protocol.hpp"

#include <cstdint>
#include <map>
#include <ostream>
#include <string>

namespace landaulet {

namespace detail {

inline std::map<std::string, std::uint64_t>*& active_metrics_slot() {
    thread_local std::map<std::string, std::uint64_t>* slot = nullptr;
    return slot;
}

class MetricScope {
public:
    MetricScope() : previous_(active_metrics_slot()) { active_metrics_slot() = &metrics_; }
    ~MetricScope() { active_metrics_slot() = previous_; }

    MetricScope(const MetricScope&) = delete;
    MetricScope& operator=(const MetricScope&) = delete;

    std::map<std::string, std::uint64_t>& metrics() { return metrics_; }

private:
    std::map<std::string, std::uint64_t> metrics_;
    std::map<std::string, std::uint64_t>* previous_;
};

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
