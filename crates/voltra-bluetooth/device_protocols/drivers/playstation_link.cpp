#include "drivers.h"
#include <algorithm>
namespace {
constexpr USHORT kVid = 0x054C, kPid = 0x0ECC;
constexpr size_t kLevelsByte = 55;
int NibbleToPercent(int n) { return (n * 100 + 7) / 15; }
std::wstring AsciiName(const std::vector<BYTE>& r) {
    std::wstring s;
    for (size_t i = 1; i < r.size() && r[i] >= 0x20 && r[i] < 0x7F; i++) s += (wchar_t)r[i];
    return s;
}
}
void PollPlayStationLink(PollContext& ctx) {
    if (ctx.IsClaimed(kVid, kPid)) return;
    auto filter = [](const HidColl& c) { return c.page() == 0xFF01 && c.usage() == 0x0020 && c.featLen() >= 64; };
    for (const HidColl* c : ctx.Find(kVid, kPid, filter)) {
        HidDev d;
        if (!d.OpenFeatureOnly(*c)) continue;
        DeviceStatus s;
        s.key = L"pslink:" + Hex4(kPid);
        s.name = L"PULSE Explore";
        s.kind = DeviceKind::Headset;
        s.via = L"PlayStation Link adapter";
        std::vector<BYTE> link, name, status;
        if (!d.GetFeature(0x82, link) || link.size() < 2) continue;
        if (link[1] == 0x00 || !d.GetFeature(0xA0, name) || !d.GetFeature(0xB0, status) ||
            status.size() <= kLevelsByte || status[0] != 0xB0) {
            s.connected = false;
            ctx.Add(s, kVid, kPid);
            return;
        }
        if (AsciiName(name) != L"PULSE Explore") return;
        BYTE levels = status[kLevelsByte];
        int left = NibbleToPercent(levels & 0x0F);
        int right = NibbleToPercent(levels >> 4);
        s.percent = std::min(left, right);
        s.detail = L"L " + std::to_wstring(left) + L"%, R " + std::to_wstring(right) + L"%";
        ctx.Add(s, kVid, kPid);
        return;
    }
}
