#pragma once
#include <cstddef>
#include <cstdint>
#include <vector>
namespace SonyHci {
constexpr std::uint8_t kBatteryInfo = 0x04;
constexpr std::uint8_t kGet = 0x01;
constexpr std::uint8_t kRet = 0x10;
constexpr std::uint8_t kNotifyActive = 0xA0;
struct Event {
    std::uint8_t id = 0, type = 0;
    std::uint16_t tid = 0;
    std::vector<std::uint8_t> payload;
};
inline std::vector<std::uint8_t> BatteryGet(std::uint16_t tid) {
    std::vector<std::uint8_t> p = { 0x01, 0x00, 0xFC, 8, 0x96, 0xC3, 0x41, kBatteryInfo, kGet,
                                    (std::uint8_t)tid, (std::uint8_t)(tid >> 8), 0 };
    unsigned sum = 0;
    for (std::size_t i = 4; i < p.size() - 1; i++) sum += p[i];
    p.back() = (std::uint8_t)sum;
    return p;
}
inline bool ParseEvent(const std::uint8_t* f, std::size_t n, Event& e) {
    if (n < 12) return false;
    if (f[0] != 0x04 || f[1] != 0xFF || f[3] != 0x00 || f[4] != 0x96 || f[5] != 0xC3) return false;
    if ((f[6] >> 4) != 0x1) return false;
    unsigned sum = 0;
    for (std::size_t i = 3; i < n - 1; i++) sum += f[i];
    if ((std::uint8_t)sum != f[n - 1]) return false;
    e.id = f[7];
    e.type = f[8];
    e.tid = (std::uint16_t)(f[9] | (f[10] << 8));
    e.payload.assign(f + 11, f + n - 1);
    return true;
}
inline bool NextSerialEvent(std::vector<std::uint8_t>& buf, Event& e) {
    while (!buf.empty()) {
        std::size_t total;
        if (buf[0] == 0x04) {
            if (buf.size() < 3) return false;
            total = 3 + (std::size_t)buf[2];
        } else if (buf[0] == 0x01) {
            if (buf.size() < 4) return false;
            total = 4 + (std::size_t)buf[3];
        } else {
            buf.erase(buf.begin());
            continue;
        }
        if (buf.size() < total) return false;
        bool ok = buf[0] == 0x04 && ParseEvent(buf.data(), total, e);
        buf.erase(buf.begin(), buf.begin() + total);
        if (ok) return true;
    }
    return false;
}
}
