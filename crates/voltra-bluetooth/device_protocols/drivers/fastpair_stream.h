#pragma once
#include <cstddef>
#include <cstdint>
namespace FastPairStream {
constexpr std::uint8_t kGroupDeviceInfo = 0x03;
constexpr std::uint8_t kCodeModelId = 0x01;
constexpr std::uint8_t kCodeBleAddress = 0x02;
struct Info {
    bool hasModelId = false;
    std::uint32_t modelId = 0;
    bool hasLeAddress = false;
    std::uint64_t leAddress = 0;
};
inline std::size_t Parse(const std::uint8_t* data, std::size_t size, Info& info) {
    std::size_t pos = 0;
    while (size - pos >= 4) {
        std::size_t len = (std::size_t)data[pos + 2] << 8 | data[pos + 3];
        if (size - pos - 4 < len) break;
        const std::uint8_t* p = data + pos + 4;
        if (data[pos] == kGroupDeviceInfo && data[pos + 1] == kCodeModelId && len == 3) {
            info.modelId = (std::uint32_t)p[0] << 16 | (std::uint32_t)p[1] << 8 | p[2];
            info.hasModelId = true;
        } else if (data[pos] == kGroupDeviceInfo && data[pos + 1] == kCodeBleAddress && len == 6) {
            std::uint64_t a = 0;
            for (int i = 0; i < 6; i++) a = a << 8 | p[i];
            info.leAddress = a;
            info.hasLeAddress = a != 0;
        }
        pos += 4 + len;
    }
    return pos;
}
}
