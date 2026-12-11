#pragma once
#include <cstddef>
#include <cstdint>
namespace Vgn {
enum class Family {
    Da,
    King,
    Kc2,
    LdMs,
    Yongjiaxin,
    Tjx,
    Weisheng,
    Beiying,
    Rongyuan,
};
enum class Channel {
    Output,
    Feature,
};
struct DeviceEntry {
    uint16_t vid;
    uint16_t pid;
    Family family;
    Channel channel;
    uint16_t usagePage;
    int usage;
    uint8_t reportId;
    bool receiver;
};
const DeviceEntry* Find(uint16_t vid, uint16_t pid);
const wchar_t* FamilyKey(Family f);
struct Reading {
    bool answered = false;
    int percent = -1;
    bool charging = false;
    int millivolts = 0;
    bool wired = false;
};
size_t BuildDaRequest(uint8_t* out, size_t cap, uint8_t cmd, uint8_t reportId);
size_t BuildKingRequest(uint8_t* out, size_t cap, uint8_t cmd);
size_t BuildKc2Request(uint8_t* out, size_t cap, uint8_t cmd);
size_t BuildLdMsRequest(uint8_t* out, size_t cap, uint8_t cmd, uint8_t sub);
size_t BuildYongjiaxinRequest(uint8_t* out, size_t cap, uint8_t cmd);
size_t BuildTjxRequest(uint8_t* out, size_t cap, uint8_t cmd);
size_t BuildWeishengRequest(uint8_t* out, size_t cap, uint8_t cmd);
size_t BuildBeiyingFeatureRequest(uint8_t* out, size_t cap, uint8_t cmd);
size_t BuildBeiyingOutputRequest(uint8_t* out, size_t cap, uint8_t cmd, uint8_t sub, uint8_t reportId);
size_t BuildRongyuanRequest(uint8_t* out, size_t cap, uint8_t cmd);
Reading DecodeDa(const uint8_t* reply, size_t size, uint8_t reportId);
Reading DecodeKing(const uint8_t* reply, size_t size, uint8_t reportId);
Reading DecodeKc2(const uint8_t* reply, size_t size, uint8_t reportId);
Reading DecodeLdMs(const uint8_t* reply, size_t size, uint8_t reportId);
Reading DecodeYongjiaxin(const uint8_t* reply, size_t size, uint8_t reportId);
Reading DecodeTjx(const uint8_t* reply, size_t size, uint8_t reportId);
Reading DecodeWeisheng(const uint8_t* reply, size_t size, uint8_t reportId);
Reading DecodeBeiyingFeature(const uint8_t* reply, size_t size, uint8_t reportId);
Reading DecodeBeiyingOutput(const uint8_t* reply, size_t size, uint8_t reportId);
Reading DecodeRongyuan(const uint8_t* reply, size_t size, uint8_t reportId);
}
