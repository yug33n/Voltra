#include "drivers.h"
#include "logitech_g435_0adf.h"
namespace {
constexpr USHORT kVid = 0x046D;
constexpr USHORT kPid = 0x0ADF;
constexpr BYTE kCatOta = 0x06;
constexpr BYTE kCatWireless = 0x0E;
constexpr BYTE kGetMode = 0xE0;
constexpr BYTE kSetMode = 0xE1;
const std::vector<BYTE> kSessionInit = { 0x50, 0x41, 0x06, 0x01, 0x0D, 0x00, 0x25, 0x34, 0x12, 0x5A,
                                         0x5A, 0x01, 0x00, 0x00, 0x00, 0xF0, 0x00, 0x00, 0x00 };
bool Transact(HidDev& d, BYTE cmd, const std::vector<BYTE>& body, int waitMs, int* mv = nullptr) {
    auto f = G435Adf::Frame(cmd, body);
    std::vector<BYTE> out(1, 0x00);
    out.insert(out.end(), f.begin(), f.end());
    d.Flush();
    if (!d.Write(out)) return false;
    ULONGLONG end = GetTickCount64() + waitMs;
    std::vector<BYTE> r;
    for (;;) {
        int left = (int)((LONGLONG)end - (LONGLONG)GetTickCount64());
        if (left <= 0) return true;
        if (d.Read(r, left) < 0) continue;
        if (mv && (*mv = G435Adf::ParseMillivolts(r.data(), r.size())) >= 0) return true;
    }
}
struct SessionGuard {
    HidDev& d;
    ~SessionGuard() { Transact(d, 0x85, { 0x02 }, 50); }
};
int ReadMillivolts(HidDev& d) {
    if (!Transact(d, 0x84, { 0x01 }, 50)) return -1;
    SessionGuard guard{ d };
    Transact(d, 0x85, { 0x01 }, 50);
    Transact(d, 0x80, kSessionInit, 450);
    BYTE seq = 2;
    auto pa = [&](BYTE cat, BYTE len, std::initializer_list<BYTE> payload) {
        auto cmd = G435Adf::Pa(cat, seq, len, payload);
        seq = (BYTE)(seq % 127 + 1);
        return cmd;
    };
    Transact(d, 0x80, pa(kCatWireless, 1, { kGetMode }), 120);
    Transact(d, 0x80, pa(kCatWireless, 2, { kSetMode, 0x01 }), 120);
    Transact(d, 0x80, pa(kCatWireless, 1, { kGetMode }), 120);
    int mv = -1;
    Transact(d, 0x80, pa(kCatOta, 1, { 0x00, 0x31 }), 250, &mv);
    return mv;
}
}
void PollLogitechG435(PollContext& ctx) {
    if (ctx.IsClaimed(kVid, kPid)) return;
    auto colls = ctx.Find(kVid, kPid, [](const HidColl& c) {
        return c.page() == 0xFF00 && c.usage() == 0x0001 && c.inLen() == 65 && c.outLen() == 65;
    });
    if (colls.empty()) return;
    HidDev d;
    if (!d.Open(*colls[0])) return;
    DeviceStatus s;
    s.key = L"g435:" + Hex4(kPid);
    s.name = L"Logitech G435";
    s.kind = DeviceKind::Headset;
    s.via = L"2.4 GHz receiver";
    int mv = ReadMillivolts(d);
    if (mv < 0) {
        s.connected = false;
        ctx.Add(s, kVid, kPid);
        return;
    }
    s.millivolts = mv;
    s.percent = G435Adf::Percent(mv);
    ctx.Add(s, kVid, kPid);
}
