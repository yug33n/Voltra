#include "drivers.h"
#include <algorithm>
namespace {
constexpr USHORT kVid = 0x3738, kViroDongle = 0x0072;
constexpr BYTE kOutId = 0x06, kInId = 0x07;
constexpr size_t kReportLen = 62;
constexpr BYTE kRaceHead = 0x05, kRaceIndication = 0x5D;
constexpr USHORT kOpBattery = 0x0CD6;
constexpr int kReads = 12, kReadDelayMs = 60;
bool IsVendorCollection(const HidColl& c) {
    return c.page() == 0xFF13 && c.usage() == 0x0001 && c.inLen() == kReportLen && c.outLen() == kReportLen;
}
int BatteryPercent(const std::vector<BYTE>& r) {
    if (r.size() < 9 || r[0] != kInId) return -1;
    size_t i = 3;
    while (i + 6 <= r.size()) {
        if (r[i] != kRaceHead) { i++; continue; }
        size_t len = r[i + 2] | (r[i + 3] << 8);
        if (len < 2 || i + 4 + len > r.size()) break;
        USHORT op = (USHORT)(r[i + 4] | (r[i + 5] << 8));
        if (r[i + 1] == kRaceIndication && op == kOpBattery && len >= 5 && r[i + 6] == 0 && r[i + 8] <= 100)
            return r[i + 8];
        i += 4 + len;
    }
    return -1;
}
int ReadLevel(const HidColl& c) {
    HidDev d;
    if (!d.Open(c)) return -1;
    std::vector<BYTE> before;
    if (!d.GetInputReport(kInId, before)) before.clear();
    std::vector<BYTE> req(kReportLen, 0);
    const BYTE ask[] = { kOutId, 0x07, 0x80, kRaceHead, 0x5A, 0x03, 0x00, 0xD6, 0x0C, 0x00 };
    std::copy(std::begin(ask), std::end(ask), req.begin());
    if (!d.Write(req)) return -1;
    for (int i = 0; i < kReads; i++) {
        Sleep(kReadDelayMs);
        std::vector<BYTE> r;
        if (!d.GetInputReport(kInId, r)) continue;
        if (!before.empty() && r == before && i + 1 < kReads) continue;
        int level = BatteryPercent(r);
        if (level >= 0) return level;
    }
    return -1;
}
}
void PollEndorfy(PollContext& ctx) {
    if (ctx.IsClaimed(kVid, kViroDongle)) return;
    for (const HidColl* c : ctx.Find(kVid, kViroDongle, IsVendorCollection)) {
        int level = ReadLevel(*c);
        ctx.Claim(kVid, kViroDongle);
        if (level < 0) return;
        DeviceStatus s;
        s.key = L"endorfy:viro";
        s.name = L"ENDORFY Viro Wireless";
        s.kind = DeviceKind::Headset;
        s.via = L"2.4 GHz dongle";
        s.percent = level;
        s.graceSec = 180;
        ctx.Add(s, kVid, kViroDongle);
        return;
    }
}
