#include "drivers.h"
#include <algorithm>
#include <cwctype>
#include <optional>
namespace {
constexpr BYTE kSwId = 0x0D;
bool IsPassthroughDongle(USHORT pid) { return pid == 0xC54F; }
class Hidpp {
public:
    bool Open(const HidColl* shortC, const HidColl* longC) {
        if (shortC) hasShort_ = s_.Open(*shortC);
        if (longC) hasLong_ = l_.Open(*longC);
        return hasShort_ || hasLong_;
    }
    bool hasLong() const { return hasLong_; }
    int Request(BYTE idx, BYTE b2, BYTE b3, std::initializer_list<BYTE> params, std::vector<BYTE>& p, BYTE& err,
                bool forceShort = false, int timeoutMs = 500) {
        bool useLong = hasLong_ && !forceShort;
        if (!useLong && !hasShort_) return -1;
        std::vector<BYTE> msg(useLong ? 20 : 7, 0);
        msg[0] = useLong ? 0x11 : 0x10;
        msg[1] = idx;
        msg[2] = b2;
        msg[3] = b3;
        size_t i = 4;
        for (BYTE v : params) if (i < msg.size()) msg[i++] = v;
        l_.Flush();
        s_.Flush();
        if (!(useLong ? l_ : s_).Write(msg)) return -1;
        ULONGLONG end = GetTickCount64() + timeoutMs;
        std::vector<BYTE> r;
        while ((LONGLONG)end - (LONGLONG)GetTickCount64() > 0) {
            for (HidDev* d : { &l_, &s_ }) {
                while (d->ok() && (LONGLONG)end - (LONGLONG)GetTickCount64() > 0 && d->Read(r, 15) >= 7) {
                    if ((r[0] != 0x10 && r[0] != 0x11) || r[1] != idx) continue;
                    if (r[2] == b2 && r[3] == b3) {
                        p.assign(r.begin() + 4, r.end());
                        return 1;
                    }
                    if ((r[2] == 0xFF || r[2] == 0x8F) && r[3] == b2 && r[4] == b3) {
                        err = r[5];
                        return 0;
                    }
                }
            }
        }
        return -1;
    }
    int Call(BYTE idx, BYTE feature, BYTE fn, std::initializer_list<BYTE> params, std::vector<BYTE>& p) {
        BYTE err = 0;
        return Request(idx, feature, (BYTE)((fn << 4) | kSwId), params, p, err) == 1 ? 1 : 0;
    }
    BYTE FeatureIndex(BYTE idx, USHORT featureId) {
        std::vector<BYTE> p;
        if (Call(idx, 0x00, 0, { (BYTE)(featureId >> 8), (BYTE)featureId }, p) && !p.empty()) return p[0];
        return 0;
    }
private:
    HidDev s_, l_;
    bool hasShort_ = false, hasLong_ = false;
};
int LiIonPercent(int mv) {
    static const int v[] = { 4186, 4067, 3989, 3922, 3859, 3811, 3778, 3751, 3717, 3671, 3646, 3579, 3500 };
    static const int p[] = { 100, 90, 80, 70, 60, 50, 40, 30, 20, 10, 5, 2, 0 };
    return Interpolate(mv, v, p, 13);
}
int HeadsetPercent(USHORT pid, int mv) {
    static const int g533v[] = { 4200, 3850, 3790, 3750, 3680, 3330 }, g533p[] = { 100, 50, 30, 20, 5, 0 };
    static const int g535v[] = { 4175, 3817, 3766, 3730, 3664, 3310 }, g535p[] = { 100, 50, 30, 20, 5, 0 };
    static const int g633v[] = { 4100, 3950, 3850, 3750, 3650, 3500, 3300, 3150 }, g633p[] = { 100, 80, 60, 40, 20, 10, 5, 0 };
    static const int g733v[] = { 4175, 4127, 4086, 4054, 4001, 3968, 3944, 3914, 3875, 3840, 3818,
                                 3800, 3783, 3771, 3759, 3744, 3725, 3695, 3675, 3630, 3341 };
    static const int g733p[] = { 100, 95, 90, 85, 80, 75, 70, 65, 60, 55, 50, 45, 40, 35, 30, 25, 20, 15, 10, 5, 0 };
    static const int gprov[] = { 4150, 3830, 3780, 3740, 3670, 3320 }, gprop[] = { 100, 50, 30, 20, 5, 0 };
    static const int proxv[] = { 4102, 4046, 3993, 3950, 3915, 3877, 3838, 3809, 3789, 3772, 3758, 3747, 3736, 3722, 3707, 3687, 3661, 3644, 3548, 3426, 3293 }, proxp[] = { 100, 95, 90, 85, 80, 75, 70, 65, 60, 55, 50, 45, 40, 35, 30, 25, 20, 15, 10, 5, 0 };
    static const int defv[] = { 4100, 3850, 3780, 3730, 3650, 3300 }, defp[] = { 100, 50, 30, 20, 5, 0 };
    switch (pid) {
        case 0x0A66: return Interpolate(mv, g533v, g533p, 6);
        case 0x0AC4: return Interpolate(mv, g535v, g535p, 6);
        case 0x0A5C: case 0x0A89: case 0x0A5B: case 0x0A87: case 0x0AFE: return Interpolate(mv, g633v, g633p, 8);
        case 0x0AB5: return Interpolate(mv, g733v, g733p, 21);
        case 0x0AAA: case 0x0ABA: return Interpolate(mv, proxv, proxp, 21);
        case 0x0AA7: case 0x0AFB: return Interpolate(mv, gprov, gprop, 6);
        default: return Interpolate(mv, defv, defp, 6);
    }
}
DeviceKind KindFromType(BYTE t) {
    switch (t) {
        case 0x00: case 0x02: return DeviceKind::Keyboard;
        case 0x03: case 0x04: case 0x05: return DeviceKind::Mouse;
        case 0x08: return DeviceKind::Headset;
        case 0x0B: case 0x0C: return DeviceKind::Gamepad;
        default: return DeviceKind::Other;
    }
}
bool ReadBattery20(Hidpp& h, BYTE idx, USHORT pid, DeviceStatus& s) {
    std::vector<BYTE> p;
    if (BYTE f = h.FeatureIndex(idx, 0x1004)) {
        if (h.Call(idx, f, 1, {}, p) && p.size() >= 3) {
            int soc = p[0], level = p[1], st = p[2];
            if (soc > 0 && soc <= 100) {
                s.percent = soc;
            } else if (level) {
                s.percent = (level & 8) ? 100 : (level & 4) ? 60 : (level & 2) ? 20 : 5;
                s.levelText = (level & 8) ? L"Full" : (level & 4) ? L"Good" : (level & 2) ? L"Low" : L"Critical";
            }
            s.charging = st == 1 || st == 2 || st == 3;
            s.full = st == 3;
            return true;
        }
    }
    if (BYTE f = h.FeatureIndex(idx, 0x1000)) {
        if (h.Call(idx, f, 0, {}, p) && p.size() >= 3) {
            int st = p[2];
            s.charging = st >= 1 && st <= 4;
            s.full = st == 3;
            s.percent = p[0] <= 100 ? p[0] : -1;
            if (s.percent == 0 && st == 3) s.percent = 100;
            return true;
        }
    }
    if (BYTE f = h.FeatureIndex(idx, 0x1001)) {
        if (h.Call(idx, f, 0, {}, p) && p.size() >= 3) {
            s.millivolts = (p[0] << 8) | p[1];
            s.charging = (p[2] & 0x80) != 0;
            if (s.millivolts) s.percent = LiIonPercent(s.millivolts);
            return true;
        }
    }
    if (BYTE f = h.FeatureIndex(idx, 0x1F20)) {
        if (h.Call(idx, f, 0, {}, p) && p.size() >= 3) {
            s.millivolts = (p[0] << 8) | p[1];
            s.charging = p[2] == 0x03;
            if (s.millivolts) s.percent = HeadsetPercent(pid, s.millivolts);
            return true;
        }
    }
    return false;
}
void ReadNameAndType20(Hidpp& h, BYTE idx, DeviceStatus& s) {
    BYTE f = h.FeatureIndex(idx, 0x0005);
    if (!f) return;
    std::vector<BYTE> p;
    if (h.Call(idx, f, 0, {}, p) && !p.empty()) {
        int len = p[0];
        std::string name;
        while ((int)name.size() < len) {
            if (!h.Call(idx, f, 1, { (BYTE)name.size() }, p) || p.empty()) break;
            size_t before = name.size();
            for (BYTE ch : p) {
                if ((int)name.size() >= len || !ch) break;
                name += (char)ch;
            }
            if (name.size() == before) break;
        }
        if (!name.empty()) {
            std::wstring w(name.begin(), name.end());
            s.name = (w.rfind(L"Logitech", 0) == 0 || w.rfind(L"G ", 0) == 0 || w.rfind(L"MX", 0) == 0) ? w : L"Logitech " + w;
        }
    }
    if (h.Call(idx, f, 2, {}, p) && !p.empty()) s.kind = KindFromType(p[0]);
}
std::wstring ReadUnitId20(Hidpp& h, BYTE idx) {
    BYTE f = h.FeatureIndex(idx, 0x0003);
    if (!f) return L"";
    std::vector<BYTE> p;
    if (!h.Call(idx, f, 0, {}, p) || p.size() < 5) return L"";
    if (!p[1] && !p[2] && !p[3] && !p[4]) return L"";
    return Hex4((USHORT)((p[1] << 8) | p[2])) + Hex4((USHORT)((p[3] << 8) | p[4]));
}
bool ReadBattery10(Hidpp& h, BYTE idx, DeviceStatus& s) {
    std::vector<BYTE> p;
    BYTE err;
    if (h.Request(idx, 0x81, 0x0D, {}, p, err, true) == 1 && p.size() >= 3 && p[0] && p[0] <= 100) {
        s.percent = p[0];
        s.charging = p[2] >= 0x21 && p[2] <= 0x26;
        return true;
    }
    if (h.Request(idx, 0x81, 0x07, {}, p, err, true) == 1 && p.size() >= 2 && p[0]) {
        static const int pct[] = { 0, 5, 10, 20, 35, 50, 75, 100 };
        s.percent = pct[p[0] > 7 ? 7 : p[0]];
        s.levelText = p[0] >= 7 ? L"Full" : p[0] >= 5 ? L"Good" : p[0] >= 3 ? L"Low" : L"Critical";
        s.charging = p[1] >= 0x21 && p[1] <= 0x26;
        return true;
    }
    return false;
}
std::wstring PhysicalKey(const HidColl& c) {
    std::wstring p = c.path;
    for (auto& ch : p) ch = towlower(ch);
    size_t a = p.find(L'#');
    size_t b = a == std::wstring::npos ? a : p.find(L'#', a + 1);
    size_t e = b == std::wstring::npos ? b : p.find(L'#', b + 1);
    if (e == std::wstring::npos) return L"";
    std::wstring hw = p.substr(a + 1, b - a - 1), inst = p.substr(b + 1, e - b - 1);
    size_t col = hw.find(L"&col");
    if (col != std::wstring::npos) hw.erase(col, 6);
    size_t amp = inst.rfind(L'&');
    if (amp != std::wstring::npos) inst.erase(amp);
    return hw + L"#" + inst;
}
bool PollLogitechDevice(PollContext& ctx, USHORT pid, const std::vector<const HidColl*>& shorts,
                        const std::vector<const HidColl*>& longs, const std::wstring& suffix) {
    if (shorts.empty() && longs.empty()) return false;
    Hidpp h;
    if (!h.Open(shorts.empty() ? nullptr : shorts[0], longs.empty() ? nullptr : longs[0])) return false;
    std::wstring product = HidProduct(longs.empty() ? *shorts[0] : *longs[0]);
    bool isReceiver = product.find(L"Receiver") != std::wstring::npos || product.find(L"USB Receiver") != std::wstring::npos;
    std::vector<BYTE> p;
    BYTE err = 0;
    std::vector<BYTE> indices;
    std::wstring path = (longs.empty() ? shorts[0] : longs[0])->path;
    for (auto& ch : path) ch = towlower(ch);
    bool bluetooth = path.find(L"{00001812-") != std::wstring::npos || path.find(L"{00001124-") != std::wstring::npos;
    const bool passthrough = IsPassthroughDongle(pid);
    if (passthrough)
        indices = { 1 };
    else if (bluetooth ||
             (!isReceiver && h.Request(0xFF, 0x00, 0x10 | kSwId, { 0, 0, 0x5A }, p, err, false, 400) == 1 && p.size() >= 3 && p[0] >= 2))
        indices = { 0xFF };
    else
        indices = { 1, 2, 3, 4, 5, 6 };
    bool any = false;
    for (BYTE idx : indices) {
        DeviceStatus s;
        s.key = L"logi:" + Hex4(pid) + suffix + L":" + std::to_wstring(idx);
        s.name = (idx == 0xFF && !product.empty()) ? product : L"Logitech wireless device";
        s.via = idx == 0xFF ? L"USB / Bluetooth" : L"Logitech receiver";
        s.graceSec = idx == 0xFF ? 0 : 1800;
        s.kind = passthrough ? DeviceKind::Mouse : GuessKind(s.name);
        int pingTimeoutMs = (idx == 0xFF) ? 400 : 1000;
        int r = h.Request(idx, 0x00, 0x10 | kSwId, { 0, 0, 0x5A }, p, err, false, pingTimeoutMs);
        bool found = false;
        if (r == 1 && p.size() >= 3 && p[0] >= 2) {
            ReadNameAndType20(h, idx, s);
            found = ReadBattery20(h, idx, pid, s);
            std::wstring unit = found ? ReadUnitId20(h, idx) : L"";
            if (!unit.empty()) {
                s.key = L"logi:unit:" + unit;
                if (idx == 0xFF) s.graceSec = 60;
            }
            if (found && s.kind == DeviceKind::Other && longs.size() && longs[0]->page() == 0xFF43) s.kind = DeviceKind::Headset;
        } else if (r == 0 && err == 0x01) {
            found = ReadBattery10(h, idx, s);
        }
        if (found) {
            if (s.kind == DeviceKind::Other) s.kind = GuessKind(s.name);
            ctx.out.push_back(s);
            any = true;
        }
    }
    return any;
}
}
void PollLogitech(PollContext& ctx) {
    for (auto [vid, pid] : ctx.Products(0x046D)) {
        const bool passthrough = IsPassthroughDongle(pid);
        auto allShorts = ctx.Find(vid, pid, [passthrough](const HidColl& c) {
            return c.outLen() == 7 &&
                   ((c.page() == 0xFF00 && c.usage() == 0x0001) ||
                    (passthrough && c.page() == 0xFF43 && c.usage() == 0x0301));
        });
        auto allLongs = ctx.Find(vid, pid, [passthrough](const HidColl& c) {
            return c.outLen() == 20 &&
                   ((c.page() == 0xFF00 && c.usage() == 0x0002) ||
                    (c.page() == 0xFF43 && (c.usage() == 0x0202 || (passthrough && c.usage() == 0x0302))));
        });
        std::vector<std::wstring> groups;
        for (const auto* list : { &allShorts, &allLongs })
            for (const HidColl* c : *list) {
                std::wstring k = PhysicalKey(*c);
                if (std::find(groups.begin(), groups.end(), k) == groups.end()) groups.push_back(k);
            }
        bool any = false;
        for (size_t g = 0; g < groups.size(); ++g) {
            std::vector<const HidColl*> shorts, longs;
            for (const HidColl* c : allShorts) if (PhysicalKey(*c) == groups[g]) shorts.push_back(c);
            for (const HidColl* c : allLongs) if (PhysicalKey(*c) == groups[g]) longs.push_back(c);
            std::wstring suffix = g ? L"#" + std::to_wstring(g + 1) : L"";
            if (PollLogitechDevice(ctx, pid, shorts, longs, suffix)) any = true;
        }
        if (any) ctx.Claim(vid, pid);
    }
}
