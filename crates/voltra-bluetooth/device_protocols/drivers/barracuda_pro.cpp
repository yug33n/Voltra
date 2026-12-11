#include "drivers.h"
#include <algorithm>
namespace {
constexpr USHORT kVid = 0x1532, kPid = 0x053A;
std::vector<BYTE> Query(BYTE cmd) {
    std::vector<BYTE> b(64, 0);
    BYTE head[] = { 0x01, 0x80, 0x08, 0x50, 0x41, 0x08, 0x08, 0x03, cmd };
    std::copy(std::begin(head), std::end(head), b.begin());
    return b;
}
std::vector<BYTE> Remote(bool on) {
    std::vector<BYTE> b(64, 0);
    BYTE head[] = { 0x01, 0x80, 0x07, 0x50, 0x41, 0x0E, 0x08, 0x02, 0xE1, (BYTE)(on ? 1 : 0) };
    std::copy(std::begin(head), std::end(head), b.begin());
    return b;
}
void Drain(HidDev& d) {
    std::vector<BYTE> r;
    for (int i = 0; i < 8 && d.Read(r, 20) > 0; i++) {}
}
int Ask(HidDev& d, BYTE cmd) {
    for (int attempt = 0; attempt < 4; attempt++) {
        Drain(d);
        if (!d.Write(Query(cmd))) return -1;
        std::vector<BYTE> r;
        for (int i = 0; i < 6; i++) {
            int n = d.Read(r, 150);
            if (n < 17) continue;
            if (r[13] == cmd && (r[14] == 0x01 || r[14] == 0x02) && r[15] > 0 && r[15] <= 32) return r[16];
        }
    }
    return -1;
}
}
void PollBarracudaPro(PollContext& ctx) {
    if (ctx.IsClaimed(kVid, kPid)) return;
    auto colls = ctx.Find(kVid, kPid, [](const HidColl& c) { return c.page() == 0xFF00 && c.outLen() >= 64; });
    if (colls.empty()) return;
    HidDev d;
    if (!d.Open(*colls[0])) return;
    DeviceStatus s;
    s.key = L"barracuda:053A";
    s.name = L"Razer Barracuda Pro";
    s.kind = DeviceKind::Headset;
    s.via = L"2.4 GHz receiver";
    bool remote = false;
    for (int attempt = 0; attempt < 3 && !remote; attempt++) {
        Drain(d);
        remote = d.Write(Remote(true));
        if (!remote) Sleep(150 * (attempt + 1));
    }
    int level = -1, charging = -1;
    if (remote) {
        Sleep(50);
        level = Ask(d, 0x21);
        if (level >= 0) charging = Ask(d, 0x2A);
        Drain(d);
        d.Write(Remote(false));
    }
    if (level < 0 || level > 100) {
        s.connected = false;
    } else {
        s.percent = level;
        s.charging = charging > 0;
    }
    ctx.Add(s, kVid, kPid);
}
