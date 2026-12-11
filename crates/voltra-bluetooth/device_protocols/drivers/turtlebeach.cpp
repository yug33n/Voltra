#include "drivers.h"
#include <cwctype>
#include <string>
namespace {
constexpr USHORT kVid = 0x10F5;
struct Model { USHORT pid; bool cable; };
const Model kModels[] = { { 0x2251, false },
                          { 0x2262, false },
                          { 0x2253, true } };
bool Send(HidDev& d, std::initializer_list<BYTE> race) {
    std::vector<BYTE> buf(62, 0);
    buf[0] = 0x06;
    buf[1] = (BYTE)race.size();
    buf[2] = 0;
    size_t i = 3;
    for (BYTE b : race) buf[i++] = b;
    return d.Write(buf);
}
void Drain(HidDev& d, int n) {
    std::vector<BYTE> r;
    for (int i = 0; i < n; i++) d.GetInputReport(0x07, r);
}
int FindLevel(const std::string& s) {
    if (s.find("\"GSI\"") == std::string::npos) return -1;
    int level = -1;
    const std::string key = "\"240\":\"";
    for (size_t p = s.find(key); p != std::string::npos; p = s.find(key, p + 1)) {
        size_t q = p + key.size();
        int v = 0, digits = 0;
        while (q < s.size() && s[q] >= '0' && s[q] <= '9' && digits < 4) v = v * 10 + (s[q++] - '0'), digits++;
        if (digits > 0 && q < s.size() && s[q] == '"' && v <= 100) level = v;
    }
    return level;
}
int ReadLevel(const HidColl& c) {
    HidDev d;
    if (!d.Open(c)) return -1;
    Drain(d, 5);
    if (!Send(d, { 0x05, 0x5A, 0x02, 0x00, 0x42, 0x99 })) return -1;
    Sleep(300);
    Drain(d, 5);
    if (!Send(d, { 0x05, 0x5A, 0x0A, 0x00, 0x02, 0x99, 0x40, 0x01, 0x00, 0x01, 0xB3, 'G', 'S', 'I' })) return -1;
    std::string payload;
    for (int i = 0; i < 30; i++) {
        Sleep(30);
        std::vector<BYTE> r;
        if (!d.GetInputReport(0x07, r) || r.size() < 3 || r[0] != 0x07) continue;
        size_t n = r[1];
        if (n > r.size() - 3) n = r.size() - 3;
        payload.append((const char*)r.data() + 3, n);
        int level = FindLevel(payload);
        if (level >= 0) return level;
    }
    return -1;
}
std::wstring ModelName(const HidColl& c) {
    std::wstring product = HidProduct(c);
    if (product.empty()) return L"Turtle Beach Stealth 700 Gen 3";
    std::wstring lower = product;
    for (auto& ch : lower) ch = (wchar_t)towlower(ch);
    if (lower.compare(0, 12, L"turtle beach") != 0) product = L"Turtle Beach " + product;
    return product;
}
}
void PollTurtleBeach(PollContext& ctx) {
    const HidColl* found = nullptr;
    const Model* foundModel = nullptr;
    int level = -1;
    for (const Model& m : kModels) {
        if (ctx.IsClaimed(kVid, m.pid)) continue;
        auto colls = ctx.Find(kVid, m.pid, [](const HidColl& c) {
            return c.page() == 0xFF13 && c.usage() == 0x0001 && c.inLen() > 0 && c.outLen() > 0;
        });
        if (colls.empty()) continue;
        if (!found) found = colls[0], foundModel = &m;
        level = ReadLevel(*colls[0]);
        if (level >= 0) {
            found = colls[0];
            foundModel = &m;
            break;
        }
    }
    if (!found) return;
    DeviceStatus s;
    s.key = L"turtlebeach:stealth700";
    s.name = ModelName(*found);
    s.kind = DeviceKind::Headset;
    s.via = foundModel->cable ? L"USB cable" : L"2.4 GHz transmitter";
    s.graceSec = 300;
    if (level < 0)
        s.asleep = true;
    else
        s.percent = level;
    ctx.Add(s, kVid, foundModel->pid);
    for (const Model& o : kModels) ctx.Claim(kVid, o.pid);
}
