#include "drivers.h"
namespace {
constexpr USHORT kVid = 0x291D;
constexpr USHORT kPid = 0x385D;
constexpr BYTE kReportId = 0x55;
constexpr BYTE kReadBattery = 0x65;
constexpr BYTE kStateDischarge = 2;
constexpr BYTE kStateCharging = 3;
constexpr BYTE kStateFull = 4;
constexpr BYTE kStateSleep = 26;
enum class Reply { None, Off, Level };
Reply ParseBattery(const std::vector<BYTE>& r, int& percent, bool& charging, bool& full) {
    if (r.size() < 4 || r[0] != kReportId || r[1] != kReadBattery) return Reply::None;
    const BYTE state = r[3];
    if (state == kStateSleep) return Reply::Off;
    percent = r[2];
    charging = state == kStateCharging;
    full = state == kStateFull;
    return percent <= 100 ? Reply::Level : Reply::None;
}
Reply QueryBattery(const HidColl& c, int& percent, bool& charging, bool& full) {
    HidDev d;
    if (!d.Open(c)) return Reply::None;
    d.Flush();
    if (!d.Write({kReportId, kReadBattery, 0x01})) return Reply::None;
    std::vector<BYTE> r;
    ULONGLONG end = GetTickCount64() + 1000;
    while ((LONGLONG)end - (LONGLONG)GetTickCount64() > 0) {
        int left = (int)((LONGLONG)end - (LONGLONG)GetTickCount64());
        if (d.Read(r, left) < 0) break;
        Reply got = ParseBattery(r, percent, charging, full);
        if (got != Reply::None) return got;
    }
    return Reply::None;
}
}
void PollMchoseV9Pro(PollContext& ctx) {
    if (ctx.IsClaimed(kVid, kPid)) return;
    for (const HidColl* c : ctx.Find(kVid, kPid, [](const HidColl& c) {
             return c.page() == 0xFF90 && c.usage() == 0x0001 && c.outLen() >= 64 && c.inLen() >= 64;
         })) {
        int pct = -1;
        bool chg = false, full = false;
        Reply got = QueryBattery(*c, pct, chg, full);
        if (got == Reply::None) continue;
        DeviceStatus s;
        s.key = L"mchose:v9pro1";
        s.name = HidProduct(*c);
        if (s.name.empty()) s.name = L"MCHOSE V9 PRO";
        s.kind = DeviceKind::Headset;
        s.via = L"2.4 GHz receiver";
        if (got == Reply::Off) {
            s.asleep = true;
        } else {
            s.percent = pct;
            s.charging = chg;
            s.full = full;
        }
        s.graceSec = 1800;
        ctx.Add(s, kVid, kPid);
        break;
    }
}
