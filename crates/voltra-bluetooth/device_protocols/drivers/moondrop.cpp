#include "drivers.h"
#include <cwctype>
namespace {
const USHORT kVid = 0x35D8;
const USHORT kGM01Pro = 0x0133;
const BYTE kReport = 0x4B, kRead = 0x80, kCmdBattery = 0x27, kCmdLink = 0x31;
bool Query(HidDev& d, BYTE cmd, BYTE payloadLen, std::vector<BYTE>& r) {
    d.Flush();
    if (!d.Write({ kReport, kRead, cmd, 0x00 })) return false;
    ULONGLONG end = GetTickCount64() + 400;
    for (;;) {
        int left = (int)((LONGLONG)end - (LONGLONG)GetTickCount64());
        if (left <= 0) return false;
        int count = d.Read(r, left);
        if (count < 0) return false;
        if (count >= 4 + payloadLen && r[0] == kReport && r[1] == kRead && r[2] == cmd &&
            r[3] >= payloadLen && count >= 4 + r[3]) return true;
    }
}
bool IsSingleCollection(const HidColl& c) {
    std::wstring p = c.path;
    for (auto& ch : p) ch = (wchar_t)towlower(ch);
    return p.find(L"&col") == std::wstring::npos;
}
bool IsConsumerControl(const HidColl& c) {
    return c.page() == 0x000C && c.usage() == 0x0001;
}
bool CanCarryWalkPlay(const HidColl& c) {
    return c.outLen() >= 4 && c.inLen() >= 10;
}
}
void PollMoondrop(PollContext& ctx) {
    if (ctx.IsClaimed(kVid, kGM01Pro)) return;
    DeviceStatus s;
    s.key = L"moondrop:" + Hex4(kGM01Pro);
    s.name = L"MOONDROP GM01 Pro";
    s.kind = DeviceKind::Headset;
    s.graceSec = 1800;
    bool found = false;
    bool dongleUnlinked = false;
    bool onCable = false;
    for (const HidColl* c : ctx.Find(kVid, kGM01Pro, IsConsumerControl)) {
#ifndef _WIN32
        if (c->iface != 3) continue;
#endif
        if (!CanCarryWalkPlay(*c)) {
            onCable |= c->iface == 3 && IsSingleCollection(*c);
            continue;
        }
        found = true;
        HidDev d;
        std::vector<BYTE> r;
        if (!d.Open(*c)) continue;
#ifdef _WIN32
        if (!d.HasInputOutputReport(kReport)) continue;
#endif
        if (Query(d, kCmdLink, 1, r) && r[4] == 0) {
            dongleUnlinked = true;
            continue;
        }
        if (Query(d, kCmdBattery, 6, r) && r[8] != 0 && r[9] <= 100) {
            s.via = L"2.4 GHz receiver";
            s.percent = r[9];
            ctx.Add(s, kVid, kGM01Pro);
            return;
        }
    }
    if (onCable) {
        s.via = L"USB cable";
        s.charging = true;
        ctx.Add(s, kVid, kGM01Pro);
    } else if (dongleUnlinked) {
        s.via = L"2.4 GHz receiver";
        s.connected = false;
        ctx.Add(s, kVid, kGM01Pro);
    } else if (found) {
        ctx.Claim(kVid, kGM01Pro);
    }
}
