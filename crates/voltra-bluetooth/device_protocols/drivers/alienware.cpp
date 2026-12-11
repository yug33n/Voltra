#include "drivers.h"
#include <algorithm>
namespace {
constexpr USHORT kVendor = 0x413C, kAw920hDongle = 0xA515;
constexpr BYTE kRequestId = 0x06, kReplyId = 0x07;
constexpr BYTE kBatteryCmd0 = 0xC0, kBatteryCmd1 = 0x0A;
constexpr int kAttempts = 3;
constexpr int kAttemptMs = 180;
constexpr int kTotalTimeoutMs = 600;
bool IsVendorCollection(const HidColl& c) {
    return c.iface == 5 && c.page() == 0xFF13 && c.usage() == 0x0001 && c.inLen() == 62 && c.outLen() == 62;
}
struct Battery {
    int percent = -1;
    bool charging = false;
};
bool DecodeBattery(const std::vector<BYTE>& r, Battery& b) {
    if (r.size() < 14 || r[0] != kReplyId || r[1] != kBatteryCmd0 || r[2] != kBatteryCmd1 || r[3] != 0x09) return false;
    BYTE x = 0;
    for (int i = 3; i <= 12; i++) x ^= r[i];
    if (x != r[13] || r[6] == 0) return false;
    int pct = r[8] == 1 ? r[11] : r[6];
    if (pct > 100) return false;
    b.percent = pct;
    b.charging = r[7] == 1;
    return true;
}
Battery QueryBattery(HidDev& d) {
    std::vector<BYTE> req(62, 0);
    req[0] = kRequestId;
    req[1] = kBatteryCmd0;
    req[2] = kBatteryCmd1;
    std::vector<BYTE> r;
    Battery b;
    ULONGLONG deadline = GetTickCount64() + kTotalTimeoutMs;
    for (int attempt = 0; attempt < kAttempts && GetTickCount64() < deadline; attempt++) {
        if (d.SetOutputAndRead(req, r, 20) > 0 && DecodeBattery(r, b)) return b;
        ULONGLONG attemptEnd = (std::min)(deadline, GetTickCount64() + kAttemptMs);
        do {
            Sleep(15);
            if (d.GetInputReport(kReplyId, r) && DecodeBattery(r, b)) return b;
        } while (GetTickCount64() < attemptEnd);
    }
    return Battery{};
}
}
void PollAlienware(PollContext& ctx) {
    if (ctx.IsClaimed(kVendor, kAw920hDongle)) return;
    for (const HidColl* c : ctx.Find(kVendor, kAw920hDongle, IsVendorCollection)) {
        HidDev d;
        if (!d.Open(*c)) continue;
        Battery b = QueryBattery(d);
        if (b.percent < 0) {
            ctx.Claim(kVendor, kAw920hDongle);
            break;
        }
        DeviceStatus s;
        s.key = L"alienware:" + Hex4(kAw920hDongle);
        s.name = L"Alienware AW920H";
        s.kind = DeviceKind::Headset;
        s.via = L"2.4 GHz dongle";
        s.percent = b.percent;
        s.charging = b.charging;
        s.graceSec = 180;
        ctx.Add(s, kVendor, kAw920hDongle);
        break;
    }
}
