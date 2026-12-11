#pragma once
#include <array>
#include <cstddef>
#include <cstdint>
namespace GameSirSapjoy {
constexpr std::uint8_t kOutputReportId = 0x07;
constexpr std::uint8_t kInputReportId = 0x06;
constexpr std::uint8_t kCmdDeviceInfo = 0x0A;
constexpr std::uint8_t kSubDeviceInfo = 0x01;
constexpr std::size_t kOutputReportLen = 32;
constexpr std::size_t kInputReportLen = 64;
struct Reading {
    std::array<std::uint8_t, 6> address{};
    bool answered = false;
    int percent = -1;
    bool charging = false;
    std::uint8_t deviceId = 0;
    std::uint8_t deviceType = 0;
};
bool BuildDeviceInfoRequest(std::uint8_t* out, std::size_t cap);
Reading DecodeDeviceInfo(const std::uint8_t* reply, std::size_t size);
}
