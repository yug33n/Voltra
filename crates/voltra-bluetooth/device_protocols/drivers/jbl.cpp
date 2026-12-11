#include "drivers.h"
namespace {
constexpr USHORT kVid = 0x0ECB;
constexpr USHORT kBatteryFeature = 0x000D;
struct Model { USHORT pid; const wchar_t* name; bool dongle; };
constexpr Model kModels[] = {
    { 0x2125, L"JBL Quantum 650 Wireless", true },  { 0x2126, L"JBL Quantum 650 Wireless", false },
    { 0x213B, L"JBL Quantum 650X Wireless", true }, { 0x213D, L"JBL Quantum 650X Wireless", false },
    { 0x2127, L"JBL Quantum 950 Wireless", true },  { 0x2128, L"JBL Quantum 950 Wireless", false },
    { 0x213E, L"JBL Quantum 950X Wireless", true }, { 0x2140, L"JBL Quantum 950X Wireless", false },
    { 0x218D, L"JBL Quantum 520 Wireless", true },  { 0x218E, L"JBL Quantum 520 Wireless", false },
    { 0x21A7, L"JBL Quantum 520X Wireless", true }, { 0x21A9, L"JBL Quantum 520X Wireless", false },
    { 0x219A, L"JBL Quantum 850 Wireless", true },  { 0x219B, L"JBL Quantum 850 Wireless", false },
};
bool GetBattery(HidDev& d, BYTE& info) {
    d.Flush();
    if (!d.SetFeature({ 0x88, 0x00, 0xDD, 0x01, 0x00, 0x01, 0x00, 0x02, 0x00, (BYTE)kBatteryFeature,
                        (BYTE)(kBatteryFeature >> 8) }))
        return false;
    ULONGLONG end = GetTickCount64() + 800;
    std::vector<BYTE> r;
    while ((LONGLONG)end - (LONGLONG)GetTickCount64() > 0) {
        int left = (int)((LONGLONG)end - (LONGLONG)GetTickCount64());
        if (d.Read(r, left) < 16) return false;
        if (r[0] != 0x86 || r[1] != 0x00 || r[2] != 0xDD || r[3] != 0x01 || r[4] != 0x00 || r[5] != 0x01) continue;
        if (r[10] & 0x80) return false;
        if (r[11] != (BYTE)kBatteryFeature || r[12] != (BYTE)(kBatteryFeature >> 8)) continue;
        if (r[13] == 0 && r[14] == 0) continue;
        info = r[15];
        return (info & 0x7F) <= 100;
    }
    return false;
}
struct Hidv1Model { USHORT pid; int iface; USHORT page; const wchar_t* name; };
constexpr Hidv1Model kHidv1Models[] = {
    { 0x206B, 3, 0x0001, L"JBL Quantum 350 Wireless" },
    { 0x205C, 5, 0, L"JBL Quantum 610 Wireless" },
    { 0x2115, 5, 0x0001, L"JBL Quantum 360 Wireless" },
    { 0x2069, 5, 0, L"JBL Quantum 810 Wireless" },
};
void PollHidv1(PollContext& ctx) {
    for (const Hidv1Model& m : kHidv1Models) {
        if (ctx.IsClaimed(kVid, m.pid)) continue;
        for (const auto* c : ctx.Find(kVid, m.pid, [&m](const HidColl& c) {
                 return c.iface == m.iface && c.featLen() >= 2 &&
                        (m.page == 0 || (c.page() == m.page && c.usage() == 0));
             })) {
            HidDev d;
            BYTE linked = 0, percent = 0;
            if (!d.OpenReadOnly(*c) || !d.GetFeatureByte(0x68, linked) || linked != 1 ||
                !d.GetFeatureByte(0x49, percent) || percent > 100) continue;
            DeviceStatus s;
            s.key = L"jbl:" + Hex4(m.pid);
            s.name = m.name;
            s.kind = DeviceKind::Headset;
            s.via = L"2.4 GHz receiver";
            s.percent = percent;
            ctx.Add(s, kVid, m.pid);
            break;
        }
    }
}
}
void PollJbl(PollContext& ctx) {
    PollHidv1(ctx);
    for (const Model& m : kModels) {
        if (ctx.IsClaimed(kVid, m.pid)) continue;
        for (const HidColl* c : ctx.Find(kVid, m.pid, [](const HidColl& c) {
                 return c.page() == 0xFF12 && c.featLen() >= 11 && c.inLen() >= 16;
             })) {
            HidDev d;
            if (!d.Open(*c)) continue;
            BYTE info = 0;
            if (!GetBattery(d, info)) continue;
            DeviceStatus s;
            s.key = L"jbl:" + Hex4(m.pid);
            s.name = m.name;
            s.kind = DeviceKind::Headset;
            s.via = m.dongle ? L"2.4 GHz receiver" : L"USB cable";
            s.percent = info & 0x7F;
            s.charging = (info & 0x80) != 0;
            ctx.Add(s, kVid, m.pid);
            break;
        }
    }
}
