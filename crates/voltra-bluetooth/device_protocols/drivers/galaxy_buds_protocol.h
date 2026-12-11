#pragma once
#include <cstddef>
#include <cstdint>
namespace GalaxyBuds {
constexpr std::uint8_t kStatusUpdated = 0x60;
constexpr std::uint8_t kExtendedStatusUpdated = 0x61;
struct Status {
    int left = -1;
    int right = -1;
    int caseLevel = -1;
};
inline std::uint16_t Crc16(const std::uint8_t* data, std::size_t size) {
    std::uint16_t crc = 0;
    for (std::size_t i = 0; i < size; i++) {
        crc ^= (std::uint16_t)(data[i] << 8);
        for (int b = 0; b < 8; b++) crc = (crc & 0x8000) ? (std::uint16_t)((crc << 1) ^ 0x1021) : (std::uint16_t)(crc << 1);
    }
    return crc;
}
inline int Level(std::uint8_t v) { return v >= 1 && v <= 100 ? v : -1; }
inline bool FindStatus(const std::uint8_t* data, std::size_t size, bool legacy, Status& out) {
    const std::uint8_t som = legacy ? 0xFE : 0xFD, eom = legacy ? 0xEE : 0xDD;
    bool found = false;
    for (std::size_t i = 0; data && i + 6 <= size; i++) {
        if (data[i] != som) continue;
        std::size_t len;
        if (legacy) {
            len = data[i + 2];
        } else {
            unsigned header = data[i + 1] | (data[i + 2] << 8);
            if (header & 0x2000) continue;
            len = header & 0x3FF;
        }
        if (len < 3 || i + 3 + len >= size || data[i + 3 + len] != eom) continue;
        const std::uint8_t* body = data + i + 3;
        std::uint16_t crc = (std::uint16_t)(body[len - 2] | (body[len - 1] << 8));
        if (Crc16(body, len - 2) != crc) continue;
        const std::uint8_t id = body[0];
        const std::uint8_t* p = body + 1;
        const std::size_t plen = len - 3;
        Status s;
        if (id == kExtendedStatusUpdated && plen >= 4) {
            s.left = Level(p[2]);
            s.right = Level(p[3]);
            if (!legacy && plen >= 8) s.caseLevel = Level(p[7]);
        } else if (id == kStatusUpdated && plen >= 3) {
            s.left = Level(p[1]);
            s.right = Level(p[2]);
            if (!legacy && plen >= 7) s.caseLevel = Level(p[6]);
        } else {
            continue;
        }
        out = s;
        found = true;
        i += 3 + len;
    }
    return found;
}
}
