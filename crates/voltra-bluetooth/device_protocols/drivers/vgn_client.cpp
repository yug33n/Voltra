#include "drivers.h"
#include "vgn_protocol.h"
#include <algorithm>
#include <cstring>
namespace {
using Vgn::Channel;
using Vgn::DeviceEntry;
using Vgn::Family;
using Vgn::Reading;
struct Ids {
    uint8_t first;
    uint8_t second;
};
uint8_t WireReportId(const DeviceEntry& e) { return e.family == Family::Kc2 ? 179 : e.reportId; }
Ids ReplyIds(const DeviceEntry& e) {
    switch (e.family) {
        case Family::Kc2: return { 179, 181 };
        case Family::Beiying: return e.channel == Channel::Feature ? Ids{ 6, 9 } : Ids{ 19, 0 };
        default: return { WireReportId(e), 0 };
    }
}
size_t BuildRequest(const DeviceEntry& e, uint8_t* out, size_t cap) {
    switch (e.family) {
        case Family::Da: return Vgn::BuildDaRequest(out, cap, 4, WireReportId(e));
        case Family::King: return Vgn::BuildKingRequest(out, cap, 8);
        case Family::Kc2: return Vgn::BuildKc2Request(out, cap, 6);
        case Family::LdMs: return Vgn::BuildLdMsRequest(out, cap, 2, 37);
        case Family::Yongjiaxin: return Vgn::BuildYongjiaxinRequest(out, cap, 0x30);
        case Family::Tjx: return Vgn::BuildTjxRequest(out, cap, 0x30);
        case Family::Weisheng: return Vgn::BuildWeishengRequest(out, cap, 26);
        case Family::Beiying:
            return e.channel == Channel::Feature
                       ? Vgn::BuildBeiyingFeatureRequest(out, cap, 135)
                       : Vgn::BuildBeiyingOutputRequest(out, cap, 0x4A, 0x01, WireReportId(e));
        case Family::Rongyuan: return Vgn::BuildRongyuanRequest(out, cap, 130);
    }
    return 0;
}
Reading Decode(const DeviceEntry& e, const uint8_t* reply, size_t size) {
    const Ids ids = ReplyIds(e);
    auto pick = [&](uint8_t reportId) {
        switch (e.family) {
            case Family::Da: return Vgn::DecodeDa(reply, size, reportId);
            case Family::King: return Vgn::DecodeKing(reply, size, reportId);
            case Family::Kc2: return Vgn::DecodeKc2(reply, size, reportId);
            case Family::LdMs: return Vgn::DecodeLdMs(reply, size, reportId);
            case Family::Yongjiaxin: return Vgn::DecodeYongjiaxin(reply, size, reportId);
            case Family::Tjx: return Vgn::DecodeTjx(reply, size, reportId);
            case Family::Weisheng: return Vgn::DecodeWeisheng(reply, size, reportId);
            case Family::Beiying:
                return e.channel == Channel::Feature ? Vgn::DecodeBeiyingFeature(reply, size, reportId)
                                                     : Vgn::DecodeBeiyingOutput(reply, size, reportId);
            case Family::Rongyuan: return Vgn::DecodeRongyuan(reply, size, reportId);
        }
        return Reading{};
    };
    Reading r = pick(ids.first);
    if (!r.answered && ids.second) r = pick(ids.second);
    return r;
}
std::vector<BYTE> WithReportId(uint8_t reportId, const uint8_t* body, size_t len) {
    std::vector<BYTE> w;
    w.reserve(len + 1);
    w.push_back(reportId);
    w.insert(w.end(), body, body + len);
    return w;
}
bool ReadReading(HidDev& d, const DeviceEntry& e, Reading& out, int timeoutMs) {
    ULONGLONG end = GetTickCount64() + (ULONGLONG)timeoutMs;
    for (;;) {
        LONGLONG left = (LONGLONG)end - (LONGLONG)GetTickCount64();
        if (left <= 0) return false;
        std::vector<BYTE> r;
        if (d.Read(r, (int)left) < 0) return false;
        Reading got = Decode(e, r.data(), r.size());
        if (got.answered) {
            out = got;
            return true;
        }
    }
}
bool QueryOutput(HidDev& d, const DeviceEntry& e, Reading& out, int timeoutMs) {
    uint8_t body[560] = {};
    size_t len = BuildRequest(e, body, sizeof(body));
    if (!len) return false;
    d.Flush();
    if (!d.Write(WithReportId(WireReportId(e), body, len))) return false;
    return ReadReading(d, e, out, timeoutMs);
}
bool QueryFeature(HidDev& d, const DeviceEntry& e, Reading& out, int timeoutMs) {
    uint8_t body[560] = {};
    size_t len = BuildRequest(e, body, sizeof(body));
    if (!len) return false;
    if (!d.SetFeature(WithReportId(WireReportId(e), body, len))) return false;
    Sleep(std::min(timeoutMs, 400) / 4);
    for (int attempt = 0; attempt < 3; attempt++) {
        std::vector<BYTE> r;
        if (!d.GetFeature(WireReportId(e), r)) return false;
        Reading got = Decode(e, r.data(), r.size());
        if (got.answered) {
            out = got;
            return true;
        }
        Sleep(60);
    }
    return false;
}
bool RongyuanFetch(HidDev& d, Reading& out) {
    uint8_t frame[64] = {};
    frame[0] = 0xF7;
    frame[7] = (uint8_t)((255 - (unsigned)frame[0]) & 0xFF);
    if (!d.SetFeature(WithReportId(0, frame, 64))) return false;
    Sleep(150);
    std::vector<BYTE> r;
    if (!d.GetFeature(0, r) || r.size() < 2) return false;
    int level = r.size() > 1 ? r[1] : -1;
    if (level >= 0 && level <= 100) {
        out.answered = true;
        out.percent = level;
    }
    frame[0] = 0xFC;
    frame[7] = (uint8_t)((255 - (unsigned)frame[0]) & 0xFF);
    d.SetFeature(WithReportId(0, frame, 64));
    Sleep(30);
    return out.answered;
}
std::vector<const HidColl*> Candidates(const PollContext& ctx, const DeviceEntry& e) {
    return ctx.Find(e.vid, e.pid, [&](const HidColl& c) {
        if (c.page() != e.usagePage || c.usage() != e.usage) return false;
        if (e.channel == Channel::Feature) return c.featLen() >= 9;
        return c.outLen() >= 8 && c.inLen() >= 8;
    });
}
std::wstring KindName(const DeviceEntry& e, const std::wstring& product) {
    switch (e.family) {
        case Family::Tjx:
        case Family::Weisheng:
        case Family::Beiying:
        case Family::Rongyuan:
            return product.empty() ? L"VGN wireless keyboard" : product;
        default:
            return product.empty() ? L"VGN wireless mouse" : product;
    }
}
DeviceKind KindOf(const DeviceEntry& e) {
    switch (e.family) {
        case Family::Tjx:
        case Family::Weisheng:
        case Family::Beiying:
        case Family::Rongyuan:
            return DeviceKind::Keyboard;
        default:
            return DeviceKind::Mouse;
    }
}
}
void PollVgnClient(PollContext& ctx) {
    std::vector<std::pair<USHORT, USHORT>> products;
    for (const auto& c : ctx.colls) {
        if (Vgn::Find(c.vid, c.pid) == nullptr) continue;
        auto key = std::make_pair(c.vid, c.pid);
        if (std::find(products.begin(), products.end(), key) == products.end()) products.push_back(key);
    }
    for (auto [vid, pid] : products) {
        const DeviceEntry* e = Vgn::Find(vid, pid);
        if (!e || ctx.IsClaimed(vid, pid)) continue;
        for (const HidColl* c : Candidates(ctx, *e)) {
            HidDev d;
            const bool feature = e->channel == Channel::Feature;
            if (feature ? !d.OpenFeatureOnly(*c) : !d.Open(*c)) continue;
            Reading r;
            bool ok = feature ? QueryFeature(d, *e, r, 1000) : QueryOutput(d, *e, r, 1000);
            if (!ok) {
                if (e->family == Family::Da) {
                    uint8_t probe[16];
                    if (Vgn::BuildDaRequest(probe, sizeof(probe), 3, WireReportId(*e)))
                        d.Write(WithReportId(WireReportId(*e), probe, 16));
                    ReadReading(d, *e, r, 300);
                } else if (e->family == Family::Rongyuan) {
                    RongyuanFetch(d, r);
                    ok = r.answered;
                }
                if (!ok && e->family != Family::Rongyuan)
                    ok = feature ? QueryFeature(d, *e, r, 900) : QueryOutput(d, *e, r, 900);
            }
            if (!ok) continue;
            DeviceStatus s;
            s.key = std::wstring(L"vgn:") + Hex4(vid) + L":" + Hex4(pid) + L":"
                    + Vgn::FamilyKey(e->family);
            s.name = KindName(*e, HidProduct(*c));
            s.kind = KindOf(*e);
            s.via = e->receiver ? L"2.4 GHz receiver" : (r.wired ? L"USB cable" : L"USB");
            s.percent = r.percent;
            s.charging = r.charging;
            s.millivolts = r.millivolts;
            s.graceSec = 1800;
            ctx.Add(s, vid, pid);
            break;
        }
    }
}
