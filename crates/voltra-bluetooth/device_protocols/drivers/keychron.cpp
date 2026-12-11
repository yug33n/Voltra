#include "drivers.h"
namespace {
const wchar_t* UltraKeyboardName(USHORT pid) {
    switch (pid) {
        case 0x1260: return L"Keychron Q6 Ultra 8K";
    }
    return nullptr;
}
bool LinkQuery(HidDev& d, BYTE cmd, std::vector<BYTE>& r, int timeoutMs) {
    std::vector<BYTE> req(33, 0);
    req[1] = cmd;
    d.Flush();
    if (!d.Write(req)) return false;
    ULONGLONG end = GetTickCount64() + timeoutMs;
    for (;;) {
        int left = (int)((LONGLONG)end - (LONGLONG)GetTickCount64());
        if (left <= 0 || d.Read(r, left) < 8) return false;
        if (r[0] == cmd) return true;
    }
}
void PollKeychronLinkKeyboard(PollContext& ctx, USHORT vid, USHORT pid) {
    if (pid == 0xD026 || pid == 0x0440) return;
    if (UltraKeyboardName(pid)) return;
    for (const HidColl* c : ctx.Find(vid, pid, [](const HidColl& c) { return c.page() == 0xFF60 && c.usage() == 0x61 && c.outLen() == 33; })) {
        HidDev d;
        if (!d.Open(*c)) continue;
        std::vector<BYTE> r;
        USHORT kbPid = 0;
        bool viaLink = LinkQuery(d, 0xB2, r, 300);
        if (viaLink) {
            int slots = r[1] < 5 ? r[1] : 5;
            for (int i = 0; i < slots && 2 + 5 * i + 4 < (int)r.size(); i++) {
                const BYTE* s = &r[2 + 5 * i];
                if ((s[0] | (s[1] << 8)) == 0x3434 && s[4]) { kbPid = (USHORT)(s[2] | (s[3] << 8)); break; }
            }
            if (!kbPid) return;
            if (UltraKeyboardName(kbPid)) return;
            if (!LinkQuery(d, 0xA4, r, 400) && !LinkQuery(d, 0xA4, r, 400)) return;
        } else {
            kbPid = pid;
            if (!LinkQuery(d, 0xA4, r, 400)) continue;
        }
        if (r[1] > 100) return;
        DeviceStatus s;
        s.key = L"keychron-kb:" + Hex4(kbPid);
        s.name = (kbPid >= 0x0A50 && kbPid <= 0x0A58) ? L"Keychron K5 Max" : L"Keychron keyboard";
        s.kind = DeviceKind::Keyboard;
        s.via = viaLink ? L"2.4 GHz receiver" : L"USB cable";
        s.percent = r[1];
        s.millivolts = r[2] | (r[3] << 8);
        s.charging = r[4] == 1;
        ctx.Add(s, vid, pid);
        return;
    }
}
void SetChecksum(std::vector<BYTE>& payload) {
    unsigned sum = 0;
    for (int i = 0; i < 63; i++) sum += payload[i];
    payload[63] = (BYTE)(0xA1 - sum);
}
std::wstring CleanName(std::wstring n) {
    if (n.empty() || n.find(L"Link") != std::wstring::npos || n.find(L"Receiver") != std::wstring::npos) return L"Keychron mouse";
    return n;
}
}
namespace {
bool Query(HidDev& d, BYTE cmd, std::vector<BYTE>& r, BYTE sub = 0x01) {
    std::vector<BYTE> payload(64, 0);
    payload[0] = cmd;
    payload[2] = 0x81;
    payload[3] = sub;
    SetChecksum(payload);
    std::vector<BYTE> req(1, 0x00);
    req.insert(req.end(), payload.begin(), payload.end());
    d.Flush();
    if (!d.Write(req)) return false;
    ULONGLONG end = GetTickCount64() + 600;
    while ((LONGLONG)end - (LONGLONG)GetTickCount64() > 0) {
        int left = (int)((LONGLONG)end - (LONGLONG)GetTickCount64());
        if (d.Read(r, left) < 13) return false;
        if (r[0] == cmd && r[3] == sub) return true;
    }
    return false;
}
constexpr USHORT kLinkKm = 0xD026;
constexpr USHORT kNapeUsb = 0x0440;
constexpr USHORT kNapeInSlot = 0x4004;
bool RawQuery(HidDev& d, std::initializer_list<BYTE> cmd, std::vector<BYTE>& r) {
    std::vector<BYTE> req(1, 0x00);
    req.insert(req.end(), cmd.begin(), cmd.end());
    req.resize(33, 0);
    d.Flush();
    if (!d.Write(req)) return false;
    ULONGLONG end = GetTickCount64() + 600;
    while ((LONGLONG)end - (LONGLONG)GetTickCount64() > 0) {
        int left = (int)((LONGLONG)end - (LONGLONG)GetTickCount64());
        int n = d.Read(r, left);
        if (n < 0) return false;
        if (n < (int)cmd.size() + 2) continue;
        bool match = true;
        size_t i = 0;
        for (BYTE b : cmd) match = match && r[i++] == b;
        if (match) return true;
    }
    return false;
}
void PollNape(PollContext& ctx) {
    for (USHORT pid : {kLinkKm, kNapeUsb}) {
        for (const HidColl* c : ctx.Find(0x3434, pid, [](const HidColl& c) { return c.page() == 0xFF60 && c.usage() == 0x61 && c.outLen() == 33; })) {
            HidDev d;
            if (!d.Open(*c)) continue;
            std::vector<BYTE> r;
            if (pid == kLinkKm) {
                if (!RawQuery(d, {0xB2}, r) || r.size() < 17) continue;
                bool connected = false;
                for (int off : {2, 7, 12})
                    if (((r[off + 2] << 8) | r[off + 3]) == kNapeInSlot) connected = r[off + 4] == 1;
                if (!connected) continue;
            }
            if (!RawQuery(d, {0xA7, 0x31}, r) || r[2] > 100) continue;
            DeviceStatus s;
            s.key = L"keychron:nape";
            s.name = L"Keychron Nape Pro";
            s.kind = DeviceKind::Mouse;
            s.via = pid == kLinkKm ? L"2.4 GHz receiver" : L"USB cable";
            s.percent = r[2];
            s.charging = r[3] != 0;
            ctx.Add(s, 0x3434, pid);
            return;
        }
    }
}
const wchar_t* Name4k(USHORT productId) {
    switch (productId) {
        case 0x0620: return L"Keychron M3 mini 4K";
        case 0x0621: return L"Keychron M4 4K";
        case 0x0622: return L"Keychron M3 mini 4K";
        case 0x0624: return L"Keychron M6 4K";
        case 0x07A0: return L"Keychron M3 4K";
    }
    return nullptr;
}
constexpr USHORT kLegacyA = 0xD030;
constexpr USHORT kLegacyC = 0xD031;
constexpr BYTE kLegacyReport = 0x51;
constexpr BYTE kLegacyStatus = 0x06;
std::wstring LegacyName(USHORT pid) {
    switch (pid) {
        case 0xD032: case 0xD033: return L"Keychron M3";
        case 0xD035: return L"Keychron M1";
        case 0xD036: case 0xD03E: return L"Keychron M3 mini";
        case 0xD03B: return L"Keychron M2";
        case 0xD03D: return L"Keychron M2 mini";
        case 0xD03F: return L"Keychron M6";
        case 0xD044: return L"Keychron M7";
        default: return L"Keychron mouse";
    }
}
void PollLegacy(PollContext& ctx) {
    for (USHORT rpid : {kLegacyA, kLegacyC}) {
        for (const HidColl* c : ctx.Find(0x3434, rpid, [](const HidColl& c) { return c.page() == 0x8C && c.featLen() >= 16; })) {
            HidDev d;
            if (!d.Open(*c) && !d.OpenFeatureOnly(*c)) continue;
            if (!d.SetFeature({kLegacyReport, kLegacyStatus})) continue;
            std::vector<BYTE> r;
            bool got = false;
            for (int i = 0; i < 5 && !got; i++) {
                Sleep(40);
                got = d.GetFeature(kLegacyReport, r) && r.size() >= 13 && r[0] == kLegacyReport && r[1] == kLegacyStatus;
            }
            if (!got || r[2] != 0x01 || (USHORT)(r[4] | (r[5] << 8)) != 0x3434 || r[11] > 100) continue;
            USHORT mpid = (USHORT)(r[6] | (r[7] << 8));
            DeviceStatus s;
            s.key = L"keychron:" + Hex4(mpid);
            s.name = LegacyName(mpid);
            s.kind = DeviceKind::Mouse;
            s.via = L"2.4 GHz receiver";
            s.percent = r[11];
            s.charging = r[12] == 0x01;
            ctx.Add(s, 0x3434, rpid);
            break;
        }
    }
}
constexpr USHORT kUltraLink8k = 0xD028;
constexpr BYTE kUltraReceiverReport = 0xB5;
constexpr BYTE kUltraMouseReport = 0xB3;
bool UltraQuery(HidDev& d, BYTE id, BYTE cmd, std::vector<BYTE>& r) {
    d.Flush();
    if (!d.Write({id, cmd})) return false;
    ULONGLONG end = GetTickCount64() + 600;
    while ((LONGLONG)end - (LONGLONG)GetTickCount64() > 0) {
        int left = (int)((LONGLONG)end - (LONGLONG)GetTickCount64());
        int n = d.Read(r, left);
        if (n < 0) return false;
        if (n >= 21 && r[1] == cmd) return true;
    }
    return false;
}
void PollUltraLink(PollContext& ctx) {
    for (const HidColl* c : ctx.Find(0x3434, kUltraLink8k, [](const HidColl& c) { return c.page() == 0xFFC1 && c.usage() == 0x01 && c.outLen() >= 21 && c.inLen() >= 21; })) {
        HidDev d;
        if (!d.Open(*c)) continue;
        std::vector<BYTE> r;
        if (!UltraQuery(d, kUltraReceiverReport, 0x03, r)) continue;
        bool connected = false;
        for (int off : {3, 8, 13}) {
            bool keyboard = UltraKeyboardName((USHORT)(r[off + 2] | (r[off + 3] << 8))) != nullptr;
            connected = connected || (!keyboard && (r[off] | r[off + 1]) != 0 && r[off + 4] != 0);
        }
        if (!connected) continue;
        if (!UltraQuery(d, kUltraMouseReport, 0x06, r)) continue;
        BYTE power = r[20];
        int percent = power & 0x7F;
        if (percent < 1 || percent > 100) continue;
        DeviceStatus s;
        s.key = L"keychron:" + Hex4(kUltraLink8k);
        s.name = CleanName(HidProduct(*c));
        s.kind = DeviceKind::Mouse;
        s.via = L"2.4 GHz receiver";
        s.percent = percent;
        s.charging = (power & 0x80) != 0;
        ctx.Add(s, 0x3434, kUltraLink8k);
        return;
    }
}
bool IsRawHid(const HidColl& c) { return c.page() == 0xFF60 && c.usage() == 0x61 && c.outLen() == 33; }
bool QueryUltraBattery(HidDev& d, DeviceStatus& s) {
    std::vector<BYTE> r;
    if (!RawQuery(d, {0xA7, 0x31}, r) || r[2] < 1 || r[2] > 100 || r[3] > 1) return false;
    s.kind = DeviceKind::Keyboard;
    s.percent = r[2];
    s.charging = r[3] != 0;
    return true;
}
void PollUltraKeyboard(PollContext& ctx) {
    for (const HidColl* c : ctx.Find(0x3434, kUltraLink8k, IsRawHid)) {
        HidDev d;
        if (!d.Open(*c)) continue;
        std::vector<BYTE> r;
        if (!RawQuery(d, {0xB2}, r) || r.size() < 17) continue;
        for (int off : {2, 7, 12}) {
            USHORT kbPid = (USHORT)(r[off + 2] | (r[off + 3] << 8));
            const wchar_t* name = UltraKeyboardName(kbPid);
            if ((r[off] | (r[off + 1] << 8)) != 0x3434 || !name || r[off + 4] != 1) continue;
            DeviceStatus s;
            if (!QueryUltraBattery(d, s)) break;
            s.key = L"keychron-kb:" + Hex4(kbPid);
            s.name = name;
            s.via = L"2.4 GHz receiver";
            s.graceSec = 1800;
            ctx.out.push_back(s);
            return;
        }
    }
    for (auto [vid, pid] : ctx.Products(0x3434)) {
        const wchar_t* name = UltraKeyboardName(pid);
        if (!name) continue;
        for (const HidColl* c : ctx.Find(vid, pid, IsRawHid)) {
            HidDev d;
            DeviceStatus s;
            if (!d.Open(*c) || !QueryUltraBattery(d, s)) continue;
            s.key = L"keychron-kb:" + Hex4(pid);
            s.name = name;
            s.via = L"USB cable";
            ctx.Add(s, vid, pid);
            break;
        }
    }
}
}
void PollKeychron(PollContext& ctx) {
    PollNape(ctx);
    PollLegacy(ctx);
    PollUltraLink(ctx);
    PollUltraKeyboard(ctx);
    for (auto [vid, pid] : ctx.Products(0x3434)) {
        for (const HidColl* c : ctx.Find(vid, pid, [](const HidColl& c) { return c.page() >= 0xFF00 && c.outLen() == 65 && c.inLen() == 65; })) {
            HidDev d;
            if (!d.Open(*c)) continue;
            std::vector<BYTE> r, r1;
            int percent = -1;
            bool charging = false, wireless = true;
            bool got1 = Query(d, 0x01, r1);
            USHORT tag = got1 ? (USHORT)(r1[6] | (r1[7] << 8)) : 0;
            if (got1 && c->page() == 0xFF0A && c->usage() == 0x01 && tag != 0x3434 && tag != 0x362D) {
                if (!Query(d, 0x41, r) || r[6] < 1 || r[6] > 100) continue;
                DeviceStatus s;
                s.key = L"keychron:" + Hex4(pid);
                s.name = CleanName(HidProduct(*c));
                std::vector<BYTE> st;
                if (Query(d, 0x40, st, 0x00)) {
                    const wchar_t* n = Name4k((USHORT)(st[4] | (st[5] << 8)));
                    if (n) s.name = n;
                }
                s.kind = DeviceKind::Mouse;
                s.via = L"2.4 GHz receiver";
                s.percent = r[6];
                s.charging = r[5] != 0;
                ctx.Add(s, vid, pid);
                break;
            }
            if (got1 && tag == 0x3434 && r1[11] <= 100) {
                percent = r1[11];
                charging = r1[10] != 0;
            } else if (Query(d, 0x41, r) && r[10] <= 3 && r[11] <= 100) {
                percent = r[11];
                charging = r[10] == 1;
            } else if (got1 && r1[10] <= 3 && r1[11] >= 1 && r1[11] <= 100 && r1[5] >= 1 && r1[5] <= 8) {
                percent = r1[11];
                charging = r1[10] == 1;
                wireless = false;
            }
            if (percent < 0) continue;
            DeviceStatus s;
            s.key = L"keychron:" + Hex4(pid);
            s.name = CleanName(HidProduct(*c));
            s.kind = DeviceKind::Mouse;
            s.via = wireless ? L"2.4 GHz receiver" : L"USB cable";
            s.percent = percent;
            s.charging = charging;
            ctx.Add(s, vid, pid);
            break;
        }
        PollKeychronLinkKeyboard(ctx, vid, pid);
    }
}
