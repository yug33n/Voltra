#include "vgn_protocol.h"
#include <algorithm>
#include <cstring>
namespace Vgn {
static const wchar_t* const kFamilyKeys[] = {
    L"da", L"king", L"kc2", L"ldms", L"yongjiaxin", L"tjx", L"weisheng", L"beiying", L"rongyuan",
};
const wchar_t* FamilyKey(Family f) {
    size_t i = (size_t)f;
    return i < sizeof(kFamilyKeys) / sizeof(kFamilyKeys[0]) ? kFamilyKeys[i] : L"vgn";
}
static const DeviceEntry kDevices[] = {
#include "vgn_table.inc"
};
const DeviceEntry* Find(uint16_t vid, uint16_t pid) {
    for (const DeviceEntry& d : kDevices)
        if (d.vid == vid && d.pid == pid) return &d;
    return nullptr;
}
namespace {
uint8_t DaChecksum(const uint8_t* frame, uint8_t reportId) {
    unsigned sum = 0;
    for (int i = 0; i < 15; i++) sum += frame[i];
    return (uint8_t)(((85 - (sum & 0xFF)) - reportId) & 0xFF);
}
uint8_t RongyuanChecksum(const uint8_t* frame) {
    unsigned sum = 0;
    for (int i = 0; i < 7; i++) sum += frame[i];
    return (uint8_t)((255 - (sum & 0xFF)) & 0xFF);
}
bool StartsWithReportId(const uint8_t* reply, size_t size, const uint8_t* ids, size_t count) {
    if (size < 2) return false;
    for (size_t i = 0; i < count; i++)
        if (ids[i] != 0 && reply[0] == ids[i]) return true;
    return false;
}
size_t SkipReportId(const uint8_t* reply, size_t size, uint8_t reportId) {
    return StartsWithReportId(reply, size, &reportId, 1) ? 1 : 0;
}
bool Plausible(int level) { return level >= 0 && level <= 100; }
}
size_t BuildDaRequest(uint8_t* out, size_t cap, uint8_t cmd, uint8_t reportId) {
    if (!out || cap < 16) return 0;
    memset(out, 0, 16);
    out[0] = cmd;
    out[15] = DaChecksum(out, reportId);
    return 16;
}
size_t BuildKingRequest(uint8_t* out, size_t cap, uint8_t cmd) {
    if (!out || cap < 8) return 0;
    memset(out, 0, 8);
    out[0] = 0x11;
    out[2] = 0x01;
    out[3] = 0x01;
    out[5] = 0x01;
    out[7] = cmd;
    return 8;
}
size_t BuildKc2Request(uint8_t* out, size_t cap, uint8_t cmd) {
    if (!out || cap < 32) return 0;
    memset(out, 0, 32);
    out[0] = cmd;
    return 32;
}
size_t BuildLdMsRequest(uint8_t* out, size_t cap, uint8_t cmd, uint8_t sub) {
    if (!out || cap < 32) return 0;
    memset(out, 0, 32);
    out[0] = cmd;
    out[1] = sub;
    return 32;
}
size_t BuildYongjiaxinRequest(uint8_t* out, size_t cap, uint8_t cmd) {
    if (!out || cap < 64) return 0;
    memset(out, 0, 64);
    out[0] = 0x55;
    out[1] = cmd;
    return 64;
}
size_t BuildTjxRequest(uint8_t* out, size_t cap, uint8_t cmd) {
    if (!out || cap < 63) return 0;
    memset(out, 0, 63);
    out[0] = cmd;
    out[1] = 0x02;
    out[3] = 2;
    return 63;
}
size_t BuildWeishengRequest(uint8_t* out, size_t cap, uint8_t cmd) {
    if (!out || cap < 7) return 0;
    out[0] = 0;
    out[1] = 0;
    out[2] = cmd;
    out[3] = 6;
    out[4] = 0;
    out[5] = 0;
    out[6] = 0;
    return 7;
}
size_t BuildBeiyingFeatureRequest(uint8_t* out, size_t cap, uint8_t cmd) {
    if (!out || cap < 520) return 0;
    memset(out, 0, 520);
    out[0] = cmd;
    out[3] = 0x01;
    out[5] = 0x02;
    return 520;
}
size_t BuildBeiyingOutputRequest(uint8_t* out, size_t cap, uint8_t cmd, uint8_t sub, uint8_t reportId) {
    if (!out || cap < 19) return 0;
    memset(out, 0, 19);
    out[0] = cmd;
    out[1] = sub;
    unsigned sum = reportId;
    for (int i = 0; i < 18; i++) sum += out[i];
    out[18] = (uint8_t)(sum & 0xFF);
    return 19;
}
size_t BuildRongyuanRequest(uint8_t* out, size_t cap, uint8_t cmd) {
    if (!out || cap < 64) return 0;
    memset(out, 0, 64);
    out[0] = cmd;
    out[7] = RongyuanChecksum(out);
    return 64;
}
Reading DecodeDa(const uint8_t* reply, size_t size, uint8_t reportId) {
    Reading r;
    size_t off = SkipReportId(reply, size, reportId);
    if (!reply || size < off + 9) return r;
    const uint8_t* d = reply + off;
    if (d[0] != 4) return r;
    int level = d[5];
    if (!Plausible(level)) return r;
    r.answered = true;
    r.percent = level;
    r.charging = d[6] == 1;
    r.millivolts = (d[7] << 8) | d[8];
    return r;
}
Reading DecodeKing(const uint8_t* reply, size_t size, uint8_t reportId) {
    Reading r;
    size_t off = SkipReportId(reply, size, reportId);
    if (!reply || size < off + 7 + 10) return r;
    const uint8_t* d = reply + off + 7;
    if (d[0] != 8) return r;
    int level = d[9];
    if (!Plausible(level)) return r;
    r.answered = true;
    r.percent = level;
    r.wired = (d[8] & 0x02) == 0;
    r.charging = r.wired;
    return r;
}
Reading DecodeKc2(const uint8_t* reply, size_t size, uint8_t reportId) {
    Reading r;
    size_t off = SkipReportId(reply, size, reportId);
    if (!reply || size < off + 20) return r;
    const uint8_t* d = reply + off;
    if (d[0] != 6) return r;
    int level = 127 & d[19];
    if (!Plausible(level)) return r;
    r.answered = true;
    r.percent = level;
    return r;
}
Reading DecodeLdMs(const uint8_t* reply, size_t size, uint8_t reportId) {
    Reading r;
    size_t off = SkipReportId(reply, size, reportId);
    if (!reply || size < off + 3) return r;
    const uint8_t* d = reply + off;
    if (d[0] == 2 && d[1] == 37) {
        int level = d[2];
        if (!Plausible(level)) return r;
        r.answered = true;
        r.percent = level;
        return r;
    }
    if (d[0] == 0x50 && size >= off + 8) {
        int level = d[7];
        if (!Plausible(level)) return r;
        r.answered = true;
        r.percent = level;
        r.wired = d[1] == 0 && d[2] == 0;
        r.charging = r.wired;
        return r;
    }
    return r;
}
Reading DecodeYongjiaxin(const uint8_t* reply, size_t size, uint8_t reportId) {
    Reading r;
    size_t off = SkipReportId(reply, size, reportId);
    if (!reply || size < off + 10) return r;
    const uint8_t* d = reply + off;
    if (d[0] != 0x55 || d[1] != 0x30) return r;
    int level = d[8];
    if (!Plausible(level)) return r;
    r.answered = true;
    r.percent = level;
    r.wired = d[9] == 1;
    r.charging = r.wired;
    return r;
}
Reading DecodeTjx(const uint8_t* reply, size_t size, uint8_t reportId) {
    Reading r;
    size_t off = SkipReportId(reply, size, reportId);
    if (!reply || size < off + 9) return r;
    const uint8_t* d = reply + off;
    if (d[0] != 0x30 || d[1] != 0x02) return r;
    if (d[3] < 2) return r;
    int level = d[7];
    if (!Plausible(level)) return r;
    r.answered = true;
    r.percent = level;
    r.charging = d[8] == 1;
    return r;
}
Reading DecodeWeisheng(const uint8_t* reply, size_t size, uint8_t reportId) {
    Reading r;
    size_t off = SkipReportId(reply, size, reportId);
    if (!reply || size < off + 9) return r;
    const uint8_t* d = reply + off;
    if (d[2] != 26) return r;
    if (d[3] == 0xFF) return r;
    int level = d[7];
    if (!Plausible(level)) return r;
    r.answered = true;
    r.percent = level;
    return r;
}
Reading DecodeBeiyingFeature(const uint8_t* reply, size_t size, uint8_t             ) {
    Reading r;
    static const uint8_t ids[] = { 6, 9 };
    size_t off = StartsWithReportId(reply, size, ids, sizeof(ids)) ? 1 : 0;
    if (!reply || size < off + 9) return r;
    int level = reply[off + 8];
    if (!Plausible(level)) return r;
    r.answered = true;
    r.percent = level;
    return r;
}
Reading DecodeBeiyingOutput(const uint8_t* reply, size_t size, uint8_t             ) {
    Reading r;
    static const uint8_t ids[] = { 19 };
    size_t off = StartsWithReportId(reply, size, ids, sizeof(ids)) ? 1 : 0;
    if (!reply || size < off + 5) return r;
    const uint8_t* d = reply + off;
    if (d[0] != 0x4A) return r;
    int level = d[4];
    if (!Plausible(level)) return r;
    r.answered = true;
    r.percent = level;
    return r;
}
Reading DecodeRongyuan(const uint8_t* reply, size_t size, uint8_t reportId) {
    Reading r;
    size_t off = 0;
    (void)reportId;
    if (!reply || size <= off) return r;
    const uint8_t* d = reply + off;
    if (size >= off + 2 && d[0] == 130 && Plausible(d[1])) {
        r.answered = true;
        r.percent = d[1];
        return r;
    }
    if (Plausible(d[0]) && d[0] != 130) {
        r.answered = true;
        r.percent = d[0];
        return r;
    }
    return r;
}
}
