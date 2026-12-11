#include "drivers.h"
namespace {
constexpr USHORT kVid = 0x3837;
constexpr USHORT kPid = 0x3033;
constexpr BYTE kFlag = 0x55;
constexpr BYTE kCmdFuncConfig = 0x05;
constexpr size_t kPayload = 8;
constexpr size_t kBattery = 32;
constexpr ULONGLONG kAskIntervalMs = 10 * 60 * 1000;
std::wstring DisplayName(const HidColl& c) {
    std::wstring name = HidProduct(c);
    const wchar_t* suffix = L" 2.4G";
    const size_t n = wcslen(suffix);
    if (name.size() > n && name.compare(name.size() - n, n, suffix) == 0) name.resize(name.size() - n);
    return name.empty() ? std::wstring(L"MCHOSE keyboard") : name;
}
bool ParseFuncConfig(const std::vector<BYTE>& r, int& percent, bool& charging) {
    if (r.size() < kPayload + kBattery + 1) return false;
    if (r[0] != 0xAA || r[1] != kCmdFuncConfig || r[5] || r[6]) return false;
    size_t size = r[4];
    if (size < kBattery + 1 || kPayload + size > r.size()) return false;
    int sum = r[4] + r[5] + r[6] + r[7];
    for (size_t i = 0; i < size; i++) sum += r[kPayload + i];
    if ((sum & 0xFF) != r[3]) return false;
    percent = r[kPayload + kBattery] & 0x7F;
    charging = (r[kPayload + kBattery] >> 7) != 0;
    return percent <= 100;
}
bool QueryBattery(const HidColl& c, int& percent, bool& charging) {
    HidDev d;
    if (!d.Open(c)) return false;
    d.Flush();
    for (int attempt = 0; attempt < 2; attempt++) {
        if (attempt) Sleep(150);
        if (!d.Write({ 0x00, kFlag, kCmdFuncConfig, 0x00, 56, 56, 0x00, 0x00, 0x00 })) continue;
        ULONGLONG end = GetTickCount64() + 500;
        std::vector<BYTE> r;
        while ((LONGLONG)end - (LONGLONG)GetTickCount64() > 0) {
            int left = (int)((LONGLONG)end - (LONGLONG)GetTickCount64());
            if (d.Read(r, left) < 0) break;
            if (ParseFuncConfig(r, percent, charging)) return true;
        }
    }
    return false;
}
}
void PollMchoseKeyboard(PollContext& ctx) {
    if (ctx.IsClaimed(kVid, kPid)) return;
    static ULONGLONG lastAsk = 0;
    static int lastPercent = -1;
    static bool lastCharging = false;
    std::vector<const HidColl*> cs = ctx.Find(kVid, kPid, [](const HidColl& c) {
        return c.inLen() == 65 && c.outLen() == 65 &&
               ((c.page() == 0x0001 && c.usage() == 0x0000) ||
                (c.page() == 0xFF31 && c.usage() == 0x0074));
    });
    if (cs.empty()) return;
    const ULONGLONG now = GetTickCount64();
    const bool ask = !lastAsk || now - lastAsk >= kAskIntervalMs;
    int percent = -1;
    bool charging = false;
    if (ask) {
        lastAsk = now;
        for (const HidColl* c : cs) {
            if (QueryBattery(*c, percent, charging)) break;
        }
    }
    if (percent < 0 && !ask) {
        percent = lastPercent;
        charging = lastCharging;
    }
    if (percent < 0 && lastPercent < 0) return;
    if (percent >= 0) {
        lastPercent = percent;
        lastCharging = charging;
    }
    DeviceStatus s;
    s.key = L"mchose:3837:3033";
    s.name = DisplayName(*cs.front());
    s.kind = DeviceKind::Keyboard;
    s.via = L"2.4 GHz receiver";
    s.graceSec = 1800;
    if (percent >= 0) {
        s.percent = Clamp100(percent);
        s.charging = charging;
    } else {
        s.asleep = true;
    }
    ctx.Add(s, kVid, kPid);
}
