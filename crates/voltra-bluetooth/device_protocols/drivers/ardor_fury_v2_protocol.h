#pragma once
#include <cstddef>
#include <cstdint>
inline int ArdorFuryV2Percent(const uint8_t* r, std::size_t n) {
    if (!r || n < 5 || r[0] != 0x03 || r[1] != 0x00 || r[2] != 0x40 ||
        (r[3] & 0x0F) != 0x03)
        return -1;
    switch (r[3] >> 4) {
        case 0x1: return 25;
        case 0x3: return 50;
        case 0x7: return 75;
        case 0xF: return 100;
        default: return -1;
    }
}
