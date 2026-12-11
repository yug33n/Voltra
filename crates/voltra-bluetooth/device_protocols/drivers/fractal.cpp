#include "drivers.h"
namespace {
constexpr BYTE kReportId = 0x02;
constexpr BYTE kTypeDongle = 0x11;
constexpr BYTE kTypeHeadset = 0xF1;
constexpr BYTE kGetDeviceState = 0x21;
bool GetState(HidDev& d, BYTE type, std::vector<BYTE>& r) {
    d.Flush();
    if (!d.Write({ kReportId, type, kGetDeviceState })) return false;
    ULONGLONG end = GetTickCount64() + 1000;
    for (;;) {
        int left = (int)((LONGLONG)end - (LONGLONG)GetTickCount64());
        if (left <= 0) return false;
        int n = d.Read(r, left);
        if (n < 0) return false;
        if (n >= 24 && r[0] == kReportId && r[1] == type && r[2] == kGetDeviceState) return true;
    }
}
}
void PollFractal(PollContext& ctx) {
    for (auto [vid, pid] : ctx.Products(0x36BC)) {
        if (pid != 0x0001 && pid != 0x2001) continue;
        bool cable = pid == 0x2001;
        for (const HidColl* c : ctx.Find(vid, pid, [](const HidColl& c) {
                 return c.page() == 0xFF00 && c.usage() == 0x0001 && c.outLen() >= 4 && c.inLen() >= 24;
             })) {
            HidDev d;
            if (!d.Open(*c)) continue;
            DeviceStatus s;
            s.key = L"fractal:scape";
            s.name = L"Fractal Scape";
            s.kind = DeviceKind::Headset;
            s.via = cable ? L"USB cable" : L"2.4 GHz dongle";
            std::vector<BYTE> r;
            if (!cable) {
                if (!GetState(d, kTypeDongle, r)) continue;
                if (r[4] != 1) {
                    s.connected = false;
                    ctx.Add(s, vid, pid);
                    break;
                }
            }
            if (!GetState(d, kTypeHeadset, r) || r[15] > 100) continue;
            s.percent = r[15];
            s.charging = r[23] == 1;
            ctx.Add(s, vid, pid);
            break;
        }
    }
}
