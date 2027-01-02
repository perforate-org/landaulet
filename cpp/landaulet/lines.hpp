// Reading the lines that tell which runs to do, for the C++17 landaulet driver.

#pragma once

#include <cstddef>
#include <cstdio>
#include <cstring>
#include <stdexcept>
#include <streambuf>
#include <string>
#include <vector>

namespace landaulet {
namespace detail {

/// The standard input by lines. `std::cin` takes each character by itself, which is slow where every
/// instruction is followed.
class LinesOfInput : public std::streambuf {
protected:
    int_type underflow() override {
        if (std::fgets(line_, sizeof line_, stdin) == nullptr) {
            return traits_type::eof();
        }
        setg(line_, line_, line_ + std::strlen(line_));
        return gptr() == egptr() ? traits_type::eof() : traits_type::to_int_type(*gptr());
    }

private:
    char line_[4096];
};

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
