#pragma once
#include <cstddef>
#include <cstdint>
namespace GameSirBle {
struct Reading {
    int percent = -1;
    bool charging = false;
};
inline bool Parse(const std::uint8_t* p, std::size_t n, Reading& out) {
    if (n == 20 && p[0] == 0xC9) { p++; n--; }
    if (n != 19) return false;
    std::uint8_t v = p[18];
    if (v == 0xFF) { out.percent = -1; out.charging = true; return true; }
    if (v > 100) return false;
    out.percent = v;
    out.charging = false;
    return true;
}
}
