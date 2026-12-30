// The nodes of a search, and which of them led to a result, for the C++17 landaulet driver.

#pragma once

#include "metrics.hpp"

#include <vector>

namespace landaulet {

namespace detail {

/// The nodes that the search is in, the innermost last: whether each led to a result yet.
inline std::vector<bool>& open_nodes() {
    thread_local std::vector<bool> open;
    return open;
}

}  // namespace detail

/// Says that the search found a result, as a solution or a better one than before, in the
/// innermost `Node`. Compiled away under `-DLANDAULET_GHOST`.
inline void useful() {
#ifndef LANDAULET_GHOST
    if (is_counting() && !detail::open_nodes().empty()) {
        detail::open_nodes().back() = true;
    }
#endif
}

/// A node of a search, from here to the end of the block: `landaulet::Node node;` first thing in
/// the call of the recursion. Where there is a result, say `useful()`.
///
/// `landaulet measure --backend driver` sets how many nodes there are (`nodes`) against how many
/// led to a result (`live`), themselves or by a node within: only the others can be pruned. Compiled
/// away under `-DLANDAULET_GHOST`.
class Node {
public:
#ifdef LANDAULET_GHOST
    // Not defaulted: a compiler would warn that the node is not used.
    Node() {}
    ~Node() {}
#else
    Node() : is_counted_(is_counting()) {
        if (is_counted_) {
            detail::open_nodes().push_back(false);
            record("nodes", 1);
            // Told also if none does.
            record("live", 0);
        }
    }
    ~Node() {
        if (!is_counted_) {
            return;
        }
        const bool is_live = detail::open_nodes().back();
        detail::open_nodes().pop_back();
        if (is_live) {
            record("live", 1);
            useful();
        }
    }
#endif

    Node(const Node&) = delete;
    Node& operator=(const Node&) = delete;

#ifndef LANDAULET_GHOST
private:
    bool is_counted_;
#endif
};

}  // namespace landaulet
