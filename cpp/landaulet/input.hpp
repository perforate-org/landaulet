// Showing an input to landaulet, and putting other bytes into it, for the C++17 landaulet driver.

#pragma once

#include <cstddef>
#include <cstdlib>
#include <cstring>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace landaulet {

namespace detail {

#if defined(__clang__)
#define LANDAULET_KEPT __attribute__((noinline))
#elif defined(__GNUC__)
#define LANDAULET_KEPT __attribute__((noipa))
#else
#define LANDAULET_KEPT
#endif

/// Where landaulet stops the program to read the input from memory, and finds out by the type of the
/// parameter what it is made of.
template <typename S>
LANDAULET_KEPT void landaulet_input(S& input) {
#if defined(__GNUC__) || defined(__clang__)
    // The name keeps this apart from the same for another type, which would be the same code.
    asm volatile("" : : "r"(&input), "r"(__PRETTY_FUNCTION__) : "memory");
#else
    (void)input;
#endif
}

/// Bytes to put into the input, and how to get there: so far on from where it starts, to where what is
/// there points, so far on from there, and so forth.
struct Patch {
    std::vector<std::size_t> steps;
    std::vector<unsigned char> bytes;

    void write_into(void* input) const {
        auto* at = static_cast<unsigned char*>(input);
        for (std::size_t step = 0; step < steps.size(); ++step) {
            if (step > 0) {
                std::memcpy(static_cast<void*>(&at), at, sizeof(unsigned char*));
            }
            at += steps[step];
        }
        std::memcpy(at, bytes.data(), bytes.size());
    }
};

/// Reads patches as `[[[8,0],"00ff"],...]`.
class PatchReader {
public:
    explicit PatchReader(std::string_view text) : rest_(text) {}

    std::vector<Patch> read() {
        std::vector<Patch> all;
        take('[');
        while (!is_next(']')) {
            Patch patch;
            take('[');
            take('[');
            do {
                patch.steps.push_back(number());
            } while (is_next(','));
            take(']');
            take(',');
            take('"');
            while (!is_next('"')) {
                const auto high = hex_digit();
                patch.bytes.push_back(static_cast<unsigned char>(high << 4U | hex_digit()));
            }
            take(']');
            is_next(',');
            all.push_back(std::move(patch));
        }
        return all;
    }

private:
    char next() {
        if (rest_.empty()) {
            throw std::runtime_error("what to put into the input ends too soon");
        }
        const char sign = rest_.front();
        rest_.remove_prefix(1);
        return sign;
    }

    void take(char sign) {
        if (next() != sign) {
            throw std::runtime_error(std::string("expected '") + sign +
                                     "' in what to put into the input");
        }
    }

    /// Takes the sign if it comes next.
    bool is_next(char sign) {
        const bool is_it = !rest_.empty() && rest_.front() == sign;
        rest_.remove_prefix(is_it ? 1 : 0);
        return is_it;
    }

    std::size_t number() {
        std::size_t value = 0;
        while (!rest_.empty() && rest_.front() >= '0' && rest_.front() <= '9') {
            value = value * 10 + static_cast<std::size_t>(next() - '0');
        }
        return value;
    }

    unsigned hex_digit() {
        constexpr std::string_view digits = "0123456789abcdef";
        const auto found = digits.find(next());
        if (found == std::string_view::npos) {
            throw std::runtime_error("expected two hexadecimal digits for each byte");
        }
        return static_cast<unsigned>(found);
    }

    std::string_view rest_;
};

/// What a run puts into the input each time that it is readied, if anything, be it nothing.
using With = std::optional<std::vector<Patch>>;

/// Shows an input to whoever watches the program, and puts into it what the run asks for.
template <typename S>
inline void put(S& input, const With& with) {
    landaulet_input(input);
    if (with) {
        for (const auto& patch : *with) {
            patch.write_into(&input);
        }
        // As it is now: from here on nothing but the function is at work.
        landaulet_input(input);
    }
}

/// Has the allocator tidy up what was freed while the runs were read. It leaves that until something
/// large is asked for, which may be in the function measured.
inline void tidy_up() {
    void* volatile large = std::malloc(std::size_t{1} << 16U);
    std::free(large);
}

}  // namespace detail
}  // namespace landaulet
