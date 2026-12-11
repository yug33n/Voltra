#include "drivers.h"
namespace {
constexpr USHORT kVgnVid = 0x372E;
constexpr USHORT kZhouWirelessPid = 0x10BB;
constexpr BYTE kReportId = 0x55;
constexpr BYTE kReadBattery = 0x65;
bool ParseBattery(const std::vector<BYTE>& r, int& percent) {
    if (r.size() >= 3 && r[0] == kReportId && r[1] == kReadBattery) {
        percent = r[2];
    } else if (r.size() >= 2 && r[0] == kReadBattery) {
        percent = r[1];
    } else {
        return false;
    }
    return percent <= 100;
}
bool QueryZhou(const HidColl& c, int& percent) {
    HidDev d;
    if (!d.Open(c)) return false;
    d.Flush();
    std::vector<BYTE> cmd = { kReportId, kReadBattery, 0x01 };
    std::vector<BYTE> r;
    int n = d.SetOutputAndRead(cmd, r, 500);
    if (n < 0) return false;
    if (ParseBattery(r, percent)) return true;
    ULONGLONG end = GetTickCount64() + 300;
    while ((LONGLONG)end - (LONGLONG)GetTickCount64() > 0) {
        int left = (int)((LONGLONG)end - (LONGLONG)GetTickCount64());
        if (d.Read(r, left) < 0) break;
        if (ParseBattery(r, percent)) return true;
    }
    return false;
}
}
void PollVgn(PollContext& ctx) {
    if (ctx.IsClaimed(kVgnVid, kZhouWirelessPid)) return;
    for (const HidColl* c : ctx.Find(kVgnVid, kZhouWirelessPid, [](const HidColl& c) {
             return c.page() == 0x000C && c.usage() == 0x0001 && c.outLen() >= 63 && c.inLen() >= 3;
         })) {
        int pct = -1;
        if (!QueryZhou(*c, pct)) continue;
        DeviceStatus s;
        s.key = L"vgn:zhou";
        s.name = HidProduct(*c);
        if (s.name.empty()) s.name = L"VGN OMNISOUND (ZHOUTING)";
        s.kind = DeviceKind::Headset;
        s.via = L"2.4 GHz receiver";
        s.percent = Clamp100(pct);
        s.graceSec = 1800;
        ctx.Add(s, kVgnVid, kZhouWirelessPid);
        break;
    }
}
