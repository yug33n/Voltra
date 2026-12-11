#include "drivers.h"
#include <algorithm>
namespace {
constexpr USHORT kVid = 0x1A2C;
constexpr USHORT kPidDongle = 0x8FFF;
constexpr USHORT kPidX98Cable = 0xA034;
constexpr USHORT kPidAk820Cable = 0xA036;
bool IsKnownPid(USHORT pid) {
    return pid == kPidDongle || pid == kPidX98Cable || pid == kPidAk820Cable;
}
bool IsCablePid(USHORT pid) {
    return pid == kPidX98Cable || pid == kPidAk820Cable;
}
const wchar_t* KnownModelName(USHORT pid) {
    if (pid == kPidX98Cable) return L"Attack Shark X98";
    if (pid == kPidAk820Cable) return L"AJAZZ AK820 Max Plus";
    return nullptr;
}
struct QueryResult {
    bool answered = false;
    bool online = false;
    int percent = -1;
};
QueryResult QueryStatus(HidDev& d) {
    std::vector<BYTE> req(65, 0);
    req[1] = 0xAA;
    req[2] = 0x55;
    req[3] = 0xCC;
    req[4] = 0x33;
    req[5] = 0x0E;
    d.Flush();
    if (!d.Write(req, 500)) return {};
    ULONGLONG end = GetTickCount64() + 600;
    for (;;) {
        int left = (int)((LONGLONG)end - (LONGLONG)GetTickCount64());
        if (left <= 0) return {};
        std::vector<BYTE> r;
        int n = d.Read(r, left);
        if (n < 0) return {};
        if (n < 7 || r[0] != 0xAA || r[1] != 0x55 || r[2] != 0xCC || r[3] != 0x33 || r[4] != 0x0E) continue;
        BYTE pct = r[5];
        BYTE state = r[6];
        if (state == 0) return { true, false, -1 };
        if (state > 3 || pct > 100) return {};
        return { true, true, (int)pct };
    }
}
std::wstring KeyboardName(const HidColl& c, USHORT knownCablePid) {
    if (const wchar_t* known = KnownModelName(c.pid)) return known;
    if (const wchar_t* known = KnownModelName(knownCablePid)) return known;
    std::wstring name = HidProduct(c);
    bool generic = name.empty() || name == L"2.4 Wireless Device" || name == L"USB Gaming Keyboard";
    return generic ? L"Wireless keyboard" : name;
}
}
void PollSemico(PollContext& ctx) {
    auto products = ctx.Products(kVid);
    USHORT knownCablePid = 0;
    for (auto [vid, pid] : products)
        if (IsCablePid(pid)) knownCablePid = pid;
    std::sort(products.begin(), products.end(), [](const auto& a, const auto& b) {
        return (a.second == kPidDongle) > (b.second == kPidDongle);
    });
    bool foundOnline = false;
    std::vector<USHORT> answeredOffline;
    for (auto [vid, pid] : products) {
        if (!IsKnownPid(pid)) continue;
        for (const HidColl* c : ctx.Find(vid, pid, [](const HidColl& c) {
                 return c.iface == 0 && c.page() == 0xFF02 && c.usage() == 0x0002 &&
                        c.inLen() == 65 && c.outLen() == 65;
             })) {
            HidDev d;
            if (!d.Open(*c)) continue;
            QueryResult q = QueryStatus(d);
            if (!q.answered) continue;
            if (!q.online) {
                answeredOffline.push_back(pid);
                break;
            }
            DeviceStatus s;
            s.key = L"semico:1A2C";
            s.name = KeyboardName(*c, knownCablePid);
            s.kind = DeviceKind::Keyboard;
            s.via = IsCablePid(pid) ? L"USB cable" : L"2.4 GHz receiver";
            s.percent = q.percent;
            s.graceSec = 1800;
            ctx.Add(s, vid, pid);
            foundOnline = true;
            break;
        }
        if (foundOnline) break;
    }
    if (foundOnline) {
        for (auto [vid, pid] : products)
            if (IsKnownPid(pid)) ctx.Claim(vid, pid);
    } else if (!answeredOffline.empty()) {
        DeviceStatus s;
        s.key = L"semico:1A2C";
        s.name = knownCablePid ? KnownModelName(knownCablePid) : L"Wireless keyboard";
        s.kind = DeviceKind::Keyboard;
        s.via = L"2.4 GHz receiver";
        s.connected = false;
        ctx.out.push_back(s);
        for (USHORT pid : answeredOffline) ctx.Claim(kVid, pid);
    }
}
