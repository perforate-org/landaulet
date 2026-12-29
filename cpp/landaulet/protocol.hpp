// Protocol JSON formatting and argument parsing for the C++ landaulet driver.

#pragma once

#include <cmath>
#include <cstdint>
#include <iomanip>
#include <map>
#include <ostream>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>

namespace landaulet {

/// Sizes of one input, keyed by variable name (e.g. "n").
class Sizes {
public:
    Sizes() = default;
    explicit Sizes(std::map<std::string, double> values) : values_(std::move(values)) {}

    double get(const std::string& name) const {
        const auto it = values_.find(name);
        if (it == values_.end()) {
            throw std::runtime_error("missing size: " + name);
        }
        return it->second;
    }

    std::size_t count(const std::string& name) const {
        return static_cast<std::size_t>(std::llround(get(name)));
    }

    const std::map<std::string, double>& entries() const { return values_; }

    void set(const std::string& name, double value) { values_[name] = value; }

private:
    std::map<std::string, double> values_;
};

/// A sequence of input sizes to measure at.
class Points {
public:
    Points() = default;
    explicit Points(std::vector<Sizes> points) : points_(std::move(points)) {}

    static Points doubling(const std::string& name, std::size_t from, std::size_t to) {
        std::vector<Sizes> out;
        for (std::size_t n = from; n <= to; n *= 2) {
            Sizes s;
            s.set(name, static_cast<double>(n));
            out.push_back(std::move(s));
            if (n > to / 2) {
                break;
            }
        }
        return Points(std::move(out));
    }

    static Points product(const Points& a, const Points& b) {
        std::vector<Sizes> out;
        for (const auto& left : a.points_) {
            for (const auto& right : b.points_) {
                Sizes merged = left;
                for (const auto& kv : right.entries()) {
                    merged.set(kv.first, kv.second);
                }
                out.push_back(std::move(merged));
            }
        }
        return Points(std::move(out));
    }

    const std::vector<Sizes>& points() const { return points_; }
    bool empty() const { return points_.empty(); }

private:
    std::vector<Sizes> points_;
};

enum class Case { Average, Worst, Amortized };
enum class Part { Fresh, Work };

namespace detail {

inline void write_json_char(std::ostream& out, unsigned char ch) {
    static constexpr std::pair<unsigned char, const char*> kEscapes[] = {
        {'"', "\\\""}, {'\\', "\\\\"}, {'\n', "\\n"}, {'\r', "\\r"}, {'\t', "\\t"},
    };
    for (const auto& kv : kEscapes) {
        if (kv.first == ch) {
            out << kv.second;
            return;
        }
    }
    out << static_cast<char>(ch);
}

inline void write_json_string(std::ostream& out, const std::string& s) {
    out << '"';
    for (unsigned char ch : s) {
        write_json_char(out, ch);
    }
    out << '"';
}

inline void write_json_number(std::ostream& out, double value) {
    if (std::isfinite(value) && std::floor(value) == value && std::abs(value) < 1e15) {
        out << static_cast<std::int64_t>(value);
    } else {
        out << std::setprecision(15) << value;
    }
}

inline void write_sizes_map(std::ostream& out, const std::map<std::string, double>& entries) {
    out << '{';
    bool first = true;
    for (const auto& kv : entries) {
        if (!first) out << ',';
        first = false;
        write_json_string(out, kv.first);
        out << ':';
        write_json_number(out, kv.second);
    }
    out << '}';
}

inline void write_points_array(std::ostream& out, const Points& pts) {
    out << '[';
    bool first = true;
    for (const auto& s : pts.points()) {
        if (!first) out << ',';
        first = false;
        write_sizes_map(out, s.entries());
    }
    out << ']';
}

inline Case parse_case(const std::string& token) {
    if (token == "average") return Case::Average;
    if (token == "worst") return Case::Worst;
    if (token == "amortized") return Case::Amortized;
    throw std::runtime_error("unknown case: " + token);
}

inline Part parse_part(const std::string& token) {
    if (token == "fresh") return Part::Fresh;
    if (token == "work") return Part::Work;
    throw std::runtime_error("unknown part: " + token);
}

inline Sizes parse_sizes(const std::vector<std::string>& args, std::size_t start) {
    Sizes sizes;
    for (std::size_t i = start; i < args.size(); ++i) {
        const auto pos = args[i].find('=');
        if (pos == std::string::npos || pos == 0 || pos + 1 >= args[i].size()) {
            throw std::runtime_error("bad size argument: " + args[i]);
        }
        sizes.set(args[i].substr(0, pos), std::stod(args[i].substr(pos + 1)));
    }
    return sizes;
}

inline char decode_escape(char esc) {
    if (esc == 'n') return '\n';
    if (esc == 't') return '\t';
    if (esc == 'r') return '\r';
    return esc;
}

inline std::string parse_json_string_token(const std::string& line, std::size_t& pos) {
    if (pos >= line.size() || line[pos] != '"') {
        throw std::runtime_error("expected '\"' in batch line");
    }
    ++pos;
    std::string out;
    while (pos < line.size() && line[pos] != '"') {
        const bool escaped = line[pos] == '\\' && pos + 1 < line.size();
        out.push_back(escaped ? decode_escape(line[++pos]) : line[pos]);
        ++pos;
    }
    if (pos >= line.size()) {
        throw std::runtime_error("unterminated string in batch line");
    }
    ++pos;
    return out;
}

inline void skip_ws(const std::string& line, std::size_t& pos) {
    while (pos < line.size() && (line[pos] == ' ' || line[pos] == '\t' || line[pos] == '\r')) {
        ++pos;
    }
}

inline std::vector<std::string> parse_json_string_array(const std::string& line) {
    std::size_t pos = 0;
    skip_ws(line, pos);
    if (pos >= line.size() || line[pos] != '[') {
        throw std::runtime_error("expected '[' in batch line");
    }
    ++pos;
    std::vector<std::string> items;
    skip_ws(line, pos);
    while (pos < line.size() && line[pos] != ']') {
        items.push_back(parse_json_string_token(line, pos));
        skip_ws(line, pos);
        if (pos < line.size() && line[pos] == ',') {
            ++pos;
            skip_ws(line, pos);
        }
    }
    return items;
}

}  // namespace detail
}  // namespace landaulet
