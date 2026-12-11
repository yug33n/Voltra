#include "drivers.h"
namespace {
constexpr USHORT kVid = 0x046A;
constexpr USHORT kPage = 0xFF1C;
constexpr USHORT kUsage = 0x0092;
constexpr size_t kLen = 64;
constexpr BYTE kReportId = 0x04;
constexpr BYTE kStatusType = 0x1A;
struct Model {
    USHORT pid;
    const wchar_t* via;
};
constexpr Model kModels[] = { { 0x00E3, L"USB cable" }, { 0x00EA, L"2.4 GHz receiver" } };
std::vector<BYTE> BuildQuery() {
    std::vector<BYTE> f(kLen, 0);
    f[0] = kReportId;
    f[3] = kStatusType;
    f[4] = 0x03;
    f[7] = 0x55;
    unsigned sum = 0;
    for (size_t i = 3; i < f.size(); ++i) sum += f[i];
    f[1] = (BYTE)(sum & 0xFF);
    f[2] = (BYTE)((sum >> 8) & 0xFF);
    return f;
}
bool IsStatusReply(const std::vector<BYTE>& r) { return r.size() >= 10 && r[0] == kReportId && r[3] == kStatusType; }
}
static bool Query(const HidColl& c, std::vector<BYTE>& reply) {
    HidDev d;
    if (!d.Open(c)) return false;
    d.Flush();
    const std::vector<BYTE> query = BuildQuery();
    for (int attempt = 0; attempt < 2; ++attempt) {
        if (!d.Write(query, 300)) return false;
        const ULONGLONG end = GetTickCount64() + 400;
        for (;;) {
            const LONGLONG left = (LONGLONG)end - (LONGLONG)GetTickCount64();
            if (left <= 0) break;
            std::vector<BYTE> r;
            if (d.Read(r, (int)left) < 0) break;
            if (IsStatusReply(r)) {
                reply = std::move(r);
                return true;
            }
        }
    }
    return false;
}
static void PollCherryXtrfy(PollContext& ctx);
static void PollCherryKeyboard(PollContext& ctx) {
    for (const Model& m : kModels) {
        if (ctx.IsClaimed(kVid, m.pid)) continue;
        for (const HidColl* c : ctx.Find(kVid, m.pid, [](const HidColl& c) {
                 return c.page() == kPage && c.usage() == kUsage && c.inLen() == kLen && c.outLen() == kLen;
             })) {
            std::vector<BYTE> reply;
            if (!Query(*c, reply)) continue;
            DeviceStatus s;
            s.key = L"cherry:mx30s";
            s.name = L"CHERRY MX 3.0S Wireless";
            s.kind = DeviceKind::Keyboard;
            s.via = m.via;
            if (reply[8] <= 100) {
                s.percent = reply[8];
                s.charging = reply[9] != 0;
            } else {
                s.asleep = true;
            }
            s.graceSec = 1800;
            ctx.Add(s, kVid, m.pid);
            return;
        }
    }
}
void PollCherry(PollContext& ctx) {
    PollCherryKeyboard(ctx);
    PollCherryXtrfy(ctx);
}
namespace {
constexpr USHORT kXtrfyPid = 0x0330;
constexpr size_t kXtrfyLen = 17;
constexpr BYTE kXtrfyReportId = 0x08;
constexpr BYTE kXtrfyLink = 0x03;
constexpr BYTE kXtrfyPower = 0x04;
std::vector<BYTE> XtrfyQuery(BYTE cmd) {
    std::vector<BYTE> f(kXtrfyLen, 0);
    f[0] = kXtrfyReportId;
    f[1] = cmd;
    unsigned sum = 0;
    for (size_t i = 0; i + 1 < f.size(); ++i) sum += f[i];
    f[kXtrfyLen - 1] = (BYTE)(0x55 - sum);
    return f;
}
bool XtrfyChecksumOk(const std::vector<BYTE>& r) {
    if (r.size() != kXtrfyLen) return false;
    unsigned sum = 0;
    for (size_t i = 0; i + 1 < r.size(); ++i) sum += r[i];
    return (BYTE)(0x55 - sum) == r[kXtrfyLen - 1];
}
bool XtrfyExchange(HidDev& d, BYTE cmd, std::vector<BYTE>& r) {
    d.Flush();
    if (!d.Write(XtrfyQuery(cmd), 300)) return false;
    const ULONGLONG end = GetTickCount64() + 500;
    for (;;) {
        const LONGLONG left = (LONGLONG)end - (LONGLONG)GetTickCount64();
        if (left <= 0) return false;
        std::vector<BYTE> frame;
        if (d.Read(frame, (int)left) < 0) return false;
        if (frame.size() == kXtrfyLen && frame[0] == kXtrfyReportId && frame[1] == cmd && XtrfyChecksumOk(frame)) {
            r = std::move(frame);
            return true;
        }
    }
}
}
static void PollCherryXtrfy(PollContext& ctx) {
    if (ctx.IsClaimed(kVid, kXtrfyPid)) return;
    for (const HidColl* c : ctx.Find(kVid, kXtrfyPid, [](const HidColl& c) {
             return c.page() == 0xFF02 && c.usage() == 0x0002 && c.inLen() == kXtrfyLen && c.outLen() == kXtrfyLen;
         })) {
        HidDev d;
        if (!d.Open(*c)) return;
        DeviceStatus s;
        std::vector<BYTE> r;
        bool answered = false;
        if (XtrfyExchange(d, kXtrfyLink, r)) {
            answered = true;
            s.connected = r[6] != 0;
        }
        if ((!answered || s.connected) && XtrfyExchange(d, kXtrfyPower, r)) {
            answered = true;
            s.connected = true;
            if (r[6] <= 100) s.percent = r[6];
            s.charging = r[7] != 0;
            s.millivolts = (r[8] << 8) | r[9];
        } else if (answered && s.connected) {
            s.asleep = true;
        }
        if (!answered) return;
        if (!s.connected) { ctx.Claim(kVid, kXtrfyPid); return; }
        s.key = L"cherry:xtrfy";
        s.name = L"Cherry XTRFY wireless mouse";
        s.kind = DeviceKind::Mouse;
        s.via = L"2.4 GHz receiver";
        s.graceSec = 1800;
        ctx.Add(s, kVid, kXtrfyPid);
        return;
    }
}
