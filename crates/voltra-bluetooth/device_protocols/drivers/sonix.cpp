#include "drivers.h"
namespace {
struct Dongle { USHORT vid, pid; int iface; };
const Dongle kDongles[] = {
    { 0x05AC, 0x024F, 3 },
    { 0x0C45, 0xFEFE, 3 },
    { 0x0C45, 0xFDFD, 3 },
    { 0x342D, 0xE479, -1 },
    { 0x342D, 0xE411, 1 },
    { 0x342D, 0xE489, 2 },
    { 0x342D, 0xE485, -1 },
    { 0x342D, 0xE4BC, -1 },
    { 0x342D, 0xE4C2, -1 },
    { 0x342D, 0xE407, -1 },
    { 0x388D, 0x0003, -1 },
    { 0x0DB0, 0x0CA0, -1 },
    { 0x36B0, 0x30BD, -1 },
    { 0x342D, 0xE51A, -1 },
    { 0x342D, 0xE487, -1 },
    { 0x342D, 0xE537, -1 },
    { 0x388D, 0x0002, -1 },
    { 0x19F5, 0x3245, -1 },
    { 0x362D, 0xD028, -1 },
    { 0x362D, 0xD030, -1 },
    { 0x362D, 0xD101, -1 },
    { 0x342D, 0xE49F, -1 },
};
const size_t kLen = 32;
BYTE Sum(const std::vector<BYTE>& b, size_t from, size_t n) {
    unsigned s = 0;
    for (size_t i = from; i < from + n; i++) s += b[i];
    return (BYTE)(s & 0xFF);
}
int QueryLevel(HidDev& d) {
    std::vector<BYTE> req(1 + kLen, 0);
    req[1] = 0x20;
    req[2] = 0x01;
    req[kLen] = Sum(req, 1, kLen - 1);
    d.Flush();
    if (!d.Write(req)) return -1;
    ULONGLONG end = GetTickCount64() + 500;
    for (;;) {
        int left = (int)((LONGLONG)end - (LONGLONG)GetTickCount64());
        if (left <= 0) return -1;
        std::vector<BYTE> r;
        int n = d.Read(r, left);
        if (n < 0) return -1;
        if (n < 4 || r[0] != 0x20 || r[1] != 0x01 || r[2] != 0x00) continue;
        return r[3];
    }
}
std::wstring KeyboardName(const HidColl& c) {
    std::wstring name = HidProduct(c);
    const std::wstring suffix = L" 2.4G";
    if (name.size() > suffix.size() && name.compare(name.size() - suffix.size(), suffix.size(), suffix) == 0)
        name.resize(name.size() - suffix.size());
    return name.empty() ? L"Wireless keyboard" : name;
}
bool IsCableCollection(const HidColl& c) {
    return c.iface == 2 && c.page() == 0xFF13 && c.usage() == 0x0001 &&
           c.inLen() == 65 && c.outLen() == 65 && c.featLen() == 65;
}
}
void PollSonix(PollContext& ctx) {
    const bool cable = !ctx.Find(0x05AC, 0x024F, IsCableCollection).empty();
    for (const Dongle& m : kDongles) {
        if (ctx.IsClaimed(m.vid, m.pid)) continue;
        for (const HidColl* c : ctx.Find(m.vid, m.pid, [&m](const HidColl& c) {
                 return (m.iface < 0 || c.iface == m.iface) && c.page() == 0xFF60 && c.usage() == 0x0061 &&
                        c.outLen() == 1 + kLen && c.inLen() == 1 + kLen;
             })) {
            HidDev d;
            if (!d.Open(*c)) continue;
            int level = QueryLevel(d);
            if (level < 0) level = QueryLevel(d);
            if (level < 0) continue;
            DeviceStatus s;
            s.key = L"sonix:" + Hex4(m.vid) + L":" + Hex4(m.pid);
            s.name = KeyboardName(*c);
            s.kind = DeviceKind::Keyboard;
            s.via = L"2.4 GHz receiver";
            s.connected = level >= 1 && level <= 100;
            if (s.connected) s.percent = level;
            if (cable) s.charging = true;
            s.graceSec = 1800;
            ctx.Add(s, m.vid, m.pid);
            return;
        }
    }
    if (cable)
        for (const HidColl* c : ctx.Find(0x05AC, 0x024F, IsCableCollection)) {
            DeviceStatus s;
            s.key = L"sonix:" + Hex4(0x05AC) + L":" + Hex4(0x024F);
            s.name = HidProduct(*c);
            if (s.name.empty()) s.name = L"VK 75";
            s.kind = DeviceKind::Keyboard;
            s.via = L"USB cable";
            s.charging = true;
            s.graceSec = 1800;
            ctx.Add(s, 0x05AC, 0x024F);
            return;
        }
}
