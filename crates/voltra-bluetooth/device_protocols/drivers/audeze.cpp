#include "drivers.h"
#include <cwctype>
#include <map>
namespace {
constexpr USHORT kVid = 0x3329;
struct Model { USHORT pid; bool cable; const wchar_t* name; };
const Model kModels[] = { { 0x4B1A, true, L"Audeze Maxwell" }, { 0x4B1E, true, L"Audeze Maxwell" },
                          { 0x4B19, false, L"Audeze Maxwell" }, { 0x4B18, false, L"Audeze Maxwell" },
                          { 0x4B29, false, L"Audeze Maxwell 2" }, { 0x4B28, false, L"Audeze Maxwell 2" } };
constexpr int kReads = 3;
constexpr int kMaxReads = 10;
constexpr int kStuckPolls = 2;
bool IsAcknowledgement(const std::vector<BYTE>& b, size_t i) {
    return i >= 3 && b[i - 3] == 0x5B && b[i - 2] == 0x03 && b[i - 1] == 0x00;
}
int FindLevel(const std::vector<BYTE>& b) {
    for (size_t i = 0; i + 4 < b.size(); i++)
        if (b[i] == 0xD6 && b[i + 1] == 0x0C && b[i + 2] == 0x00 && b[i + 3] == 0x00 && b[i + 4] <= 100 &&
            !IsAcknowledgement(b, i))
            return b[i + 4];
    return -1;
}
bool IsEmptyFrame(const std::vector<BYTE>& r) { return r.size() >= 3 && r[0] == 0x07 && r[1] == 0x00; }
struct Reading {
    int level = -1;
    bool silent = false;
};
Reading ReadLevel(const HidColl& c) {
    Reading out;
    HidDev d;
    if (!d.Open(c)) return out;
    std::vector<BYTE> req(62, 0);
    BYTE q[] = { 0x06, 0x07, 0x80, 0x05, 0x5A, 0x03, 0x00, 0xD6, 0x0C };
    std::copy(std::begin(q), std::end(q), req.begin());
    if (!d.Write(req)) return out;
    int frames = 0, empty = 0;
    for (int i = 0; i < kMaxReads; i++) {
        if (i >= kReads && (out.level >= 0 || frames == 0)) break;
        Sleep(60);
        std::vector<BYTE> r;
        if (!d.GetInputReport(0x07, r)) continue;
        frames++;
        if (IsEmptyFrame(r)) empty++;
        int l = FindLevel(r);
        if (l >= 0) out.level = l;
    }
    out.silent = out.level < 0 && frames > 0 && empty == frames;
    return out;
}
}
void PollAudeze(PollContext& ctx) {
    static std::map<USHORT, ULONGLONG> firstSeen;
    static std::map<USHORT, int> silentPolls;
    for (const Model& m : kModels) {
        if (ctx.IsClaimed(kVid, m.pid)) continue;
        auto colls = ctx.Find(kVid, m.pid, [](const HidColl& c) { return c.page() == 0xFF13 && c.usage() == 0x0001 && c.inLen() > 0; });
        if (colls.empty()) {
            firstSeen.erase(m.pid);
            silentPolls.erase(m.pid);
            continue;
        }
        std::wstring product = HidProduct(*colls[0]);
        std::wstring lower = product;
        for (auto& ch : lower) ch = (wchar_t)towlower(ch);
        if (!m.cable && lower.size() >= 6 && lower.compare(lower.size() - 6, 6, L"dongle") == 0) {
            ctx.Claim(kVid, m.pid);
            firstSeen.erase(m.pid);
            silentPolls.erase(m.pid);
            continue;
        }
        Reading r = ReadLevel(*colls[0]);
        int& silent = silentPolls[m.pid];
        silent = r.silent ? silent + 1 : 0;
        ULONGLONG now = GetTickCount64();
        if (!firstSeen.count(m.pid)) firstSeen[m.pid] = now;
        DeviceStatus s;
        s.key = L"audeze:maxwell";
        s.name = m.name;
        s.kind = DeviceKind::Headset;
        s.via = m.cable ? L"USB cable" : L"2.4 GHz dongle";
        s.graceSec = 300;
        if (!m.cable && silent >= kStuckPolls) {
            s.note = L"unplug the dongle and plug it back in";
        } else if (r.level < 0 || (r.level == 0 && now - firstSeen[m.pid] < 90000)) {
            s.asleep = true;
        } else {
            s.percent = r.level;
            s.charging = m.cable;
        }
        ctx.Add(s, kVid, m.pid);
        for (const Model& o : kModels) ctx.Claim(kVid, o.pid);
        return;
    }
}
