#include "drivers.h"
#include <algorithm>
#include <cstring>
#include <initializer_list>
#include <iterator>
namespace {
struct Receiver {
    USHORT vid, pid;
};
const Receiver kReceivers[] = { { 0x3554, 0xFA09 }, { 0x3554, 0xFB40 }, { 0x41E4, 0x2001 }, { 0x05AC, 0x024F } };
bool IsAppleId(USHORT vid, USHORT pid) { return vid == 0x05AC && pid == 0x024F; }
bool IsByCollection(const HidColl& c) {
    if (!IsAppleId(c.vid, c.pid))
        return (c.page() == 0xFF02 || c.page() == 0xFF04) && c.usage() == 0x0002 && c.outLen() >= 20 && c.inLen() >= 20;
    return c.iface == 1 && c.page() == 0xFF02 && c.usage() == 0x0002 && c.inLen() == 20 && c.outLen() == 20;
}
bool HasMchoseLayout(const PollContext& ctx, USHORT vid, USHORT pid) {
    return !ctx.Find(vid, pid, [](const HidColl& c) {
                   return c.iface == 1 && c.page() == 0xFF04 && c.usage() == 0x0002 && c.featLen() > 0 &&
                          c.inLen() == 0 && c.outLen() == 0;
               }).empty();
}
struct Model {
    BYTE code[6];
    const wchar_t* name;
};
const Model kModels[] = {
    { { 0x03, 0x00, 0x00, 0x00, 0x02, 0x1C }, L"MCHOSE G87" },
    { { 0x03, 0x00, 0x00, 0x00, 0x00, 0x77 }, L"MCHOSE K99" },
    { { 0x03, 0x00, 0x00, 0x00, 0x01, 0xDF }, L"MCHOSE K99 V2" },
    { { 0x03, 0x00, 0x00, 0x00, 0x01, 0x32 }, L"MCHOSE G98" },
    { { 0x03, 0x00, 0x00, 0x00, 0x00, 0xD6 }, L"MCHOSE X75" },
    { { 0x0A, 0x00, 0x00, 0x00, 0x00, 0x03 }, L"MCHOSE G98 Pro" },
    { { 0x03, 0x00, 0x00, 0x00, 0x01, 0xC6 }, L"MCHOSE X75 V2" },
    { { 0x03, 0x00, 0x00, 0x00, 0x01, 0x15 }, L"MCHOSE G75 Pro" },
    { { 0x0A, 0x00, 0x00, 0x00, 0x00, 0x18 }, L"MCHOSE G98 V2" },
    { { 0x0A, 0x00, 0x00, 0x00, 0x00, 0x2B }, L"MCHOSE UT98" },
    { { 0x0A, 0x00, 0x00, 0x00, 0x00, 0x01 }, L"MCHOSE Z75" },
    { { 0x0A, 0x00, 0x00, 0x00, 0x00, 0x09 }, L"MCHOSE Z75S" },
    { { 0x03, 0x00, 0x00, 0x00, 0x01, 0xC7 }, L"MCHOSE KX75" },
    { { 0x03, 0x00, 0x00, 0x00, 0x01, 0x74 }, L"MCHOSE GX87" },
    { { 0x03, 0x00, 0x00, 0x00, 0x01, 0xED }, L"MCHOSE GX87 V2" },
    { { 0x03, 0x00, 0x00, 0x00, 0x01, 0x35 }, L"MCHOSE K87" },
    { { 0x03, 0x00, 0x00, 0x00, 0x03, 0x35 }, L"MCHOSE G75 V2" },
    { { 0x0A, 0x00, 0x00, 0x00, 0x00, 0x34 }, L"MCHOSE G87 V2" },
    { { 0x03, 0x00, 0x00, 0x00, 0x00, 0x6A }, L"Redragon Horus Pro" },
    { { 0x03, 0x00, 0x00, 0x00, 0x03, 0xDA }, L"Redragon Horus Pro V2" },
};
BYTE Sum(const std::vector<BYTE>& b, size_t n) {
    unsigned s = 0;
    for (size_t i = 0; i < n; i++) s += b[i];
    return (BYTE)(s & 0xFF);
}
bool SendRequest(HidDev& d, BYTE cmd, BYTE packets) {
    std::vector<BYTE> req(20, 0);
    req[0] = 0x13;
    req[1] = cmd;
    req[2] = packets;
    req[19] = Sum(req, 19);
    return d.Write(req);
}
bool Exchange(HidDev& d, BYTE cmd, std::vector<BYTE>& r, int totalMs) {
    const ULONGLONG start = GetTickCount64(), end = start + totalMs;
    const int kResendMs = 1300;
    int sent = 0;
    d.Flush();
    for (;;) {
        LONGLONG now = (LONGLONG)GetTickCount64();
        if (now >= (LONGLONG)end) return false;
        if (now >= (LONGLONG)start + (LONGLONG)sent * kResendMs) {
            if (!SendRequest(d, cmd, (BYTE)(sent & 1))) return false;
            ++sent;
        }
        LONGLONG nextSend = (LONGLONG)start + (LONGLONG)sent * kResendMs;
        int wait = (int)(std::min<LONGLONG>(nextSend, (LONGLONG)end) - now);
        if (wait < 1) wait = 1;
        ULONGLONG before = GetTickCount64();
        int n = d.Read(r, wait);
        if (n < 0 && (int)(GetTickCount64() - before) + 20 < wait) return false;
        if (n < 20) continue;
        if (r[0] != 0x13) continue;
        if ((r[1] & 0x7F) != cmd) continue;
        if (std::all_of(r.begin() + 4, r.begin() + 19, [](BYTE b) { return b == 0; })) continue;
        bool checksum = r[19] == Sum(r, 19);
        bool mchose = r[19] == 0 && r[2] == 1 && r[3] == 0;
        if (!checksum && !mchose) continue;
        return true;
    }
}
const wchar_t* IdentifyModel(HidDev& d) {
    std::vector<BYTE> r;
    if (!Exchange(d, 0x05, r, 1300)) return nullptr;
    for (size_t off : { (size_t)5, (size_t)4 })
        for (const auto& m : kModels)
            if (std::memcmp(&r[off], m.code, 6) == 0) return m.name;
    return nullptr;
}
constexpr BYTE kHeroId = 0x09, kHeroMagic = 0x66;
constexpr BYTE kHeroData = 0x0E, kHeroAck = 0x00, kHeroTrailerHost = 0x08, kHeroTrailerDev = 0x07;
constexpr int kHeroDeadlineMs = 1000;
constexpr int kHeroResendMs = 150;
BYTE SumRange(const std::vector<BYTE>& b, size_t from, size_t to) {
    unsigned s = 0;
    for (size_t i = from; i < to; i++) s += b[i];
    return (BYTE)(s & 0xFF);
}
std::vector<BYTE> HeroHeader(int counter, BYTE index, BYTE type) {
    std::vector<BYTE> f(20, 0);
    f[0] = kHeroId;
    f[1] = kHeroMagic;
    f[2] = (BYTE)(0x05 | ((counter & 4) ? 0x80 : 0));
    f[3] = (BYTE)(index | ((counter & 2) ? 0x80 : 0));
    f[4] = (BYTE)(type | ((counter & 1) ? 0x80 : 0));
    return f;
}
std::vector<BYTE> HeroDataFrame(int counter, BYTE index, const std::vector<BYTE>& msg) {
    std::vector<BYTE> f = HeroHeader(counter, index, kHeroData);
    for (int i = 0; i < 14; i++) f[5 + i] = msg[(index - 1) * 14 + i];
    f[19] = SumRange(f, 1, 19);
    return f;
}
std::vector<BYTE> HeroTrailer(int counter, const std::vector<BYTE>& msg) {
    std::vector<BYTE> f = HeroHeader(counter, 5, kHeroTrailerHost);
    f[12] = (BYTE)(0xFF - SumRange(msg, 0, msg.size()));
    f[13] = SumRange(f, 1, 13);
    return f;
}
std::vector<BYTE> HeroAck(const std::vector<BYTE>& r) {
    std::vector<BYTE> f(20, 0);
    f[0] = kHeroId;
    f[1] = kHeroMagic;
    f[2] = r[2];
    f[3] = r[3];
    f[4] = (BYTE)(r[4] & 0x80);
    f[5] = SumRange(f, 1, 5);
    return f;
}
bool IsAckFor(const std::vector<BYTE>& r, const std::vector<BYTE>& f) {
    return (r[4] & 0x7F) == kHeroAck && r[2] == f[2] && r[3] == f[3] && (r[4] & 0x80) == (f[4] & 0x80) &&
            r[5] == SumRange(r, 1, 5);
}
class HeroLink {
public:
    explicit HeroLink(HidDev& d) : d_(d), end_(GetTickCount64() + kHeroDeadlineMs) {}
    bool SendMessage(const std::vector<BYTE>& msg) {
        int counter = 1;
        for (BYTE i = 1; i <= 4; i++, counter = (counter + 1) & 7)
            if (!SendFrame(HeroDataFrame(counter, i, msg))) return false;
        return SendFrame(HeroTrailer(counter, msg));
    }
    bool WaitForBattery() {
        std::vector<BYTE> r;
        while (!(level_ >= 0 && replyDone_)) {
            if (!ReadFrame(r, Remaining())) break;
        }
        return level_ >= 0;
    }
    int level() const { return level_; }
    bool charging() const { return flags_ >= 0 && (flags_ & 0x10) != 0; }
private:
    int Remaining() const {
        LONGLONG left = (LONGLONG)end_ - (LONGLONG)GetTickCount64();
        return left > 0 ? (int)left : 0;
    }
    bool SendFrame(const std::vector<BYTE>& f) {
        std::vector<BYTE> r;
        while (Remaining() > 0) {
            if (!d_.Write(f)) return false;
            ULONGLONG resendAt = GetTickCount64() + kHeroResendMs;
            for (;;) {
                LONGLONG wait = std::min<LONGLONG>((LONGLONG)resendAt - (LONGLONG)GetTickCount64(), Remaining());
                if (wait <= 0) break;
                if (!ReadFrame(r, (int)wait)) {
                    if (ioError_) return false;
                    break;
                }
                if (IsAckFor(r, f)) return true;
            }
        }
        return false;
    }
    bool ReadFrame(std::vector<BYTE>& r, int waitMs) {
        for (;;) {
            if (waitMs <= 0) return false;
            ULONGLONG before = GetTickCount64();
            int n = d_.Read(r, waitMs);
            int took = (int)(GetTickCount64() - before);
            if (n < 0 && took + 20 < waitMs) {
                ioError_ = true;
                return false;
            }
            if (n < 0) return false;
            waitMs -= took;
            if (n < 20 || r[0] != kHeroId || r[1] != kHeroMagic) continue;
            BYTE type = r[4] & 0x7F;
            if (type == kHeroData) {
                if (r[19] != SumRange(r, 1, 19)) continue;
                d_.Write(HeroAck(r));
                if ((r[3] & 0x7F) == 1) Inspect(r);
            } else if (type == kHeroTrailerDev) {
                d_.Write(HeroAck(r));
                if (inReply_) replyDone_ = true;
                inReply_ = false;
            }
            return true;
        }
    }
    void Inspect(const std::vector<BYTE>& r) {
        inReply_ = false;
        if (r[5] == 0x87 && r[11] >= 1 && r[11] <= 100) {
            level_ = r[11];
            flags_ = r[12];
            inReply_ = true;
        } else if (r[5] == 0xFE && r[6] == 0x05 && r[7] >= 1 && r[7] <= 100 && level_ < 0) {
            level_ = r[7];
            flags_ = r[8];
        }
    }
    HidDev& d_;
    ULONGLONG end_;
    int level_ = -1, flags_ = -1;
    bool inReply_ = false, replyDone_ = false, ioError_ = false;
};
bool QueryHeroBattery(HidDev& d, int& level, bool& charging) {
    std::vector<BYTE> msg(56, 0);
    msg[0] = 0x09;
    msg[1] = 0x87;
    msg[4] = 0x01;
    d.Flush();
    HeroLink link(d);
    if (!link.SendMessage(msg)) return false;
    if (!link.WaitForBattery()) return false;
    level = link.level();
    charging = link.charging();
    return true;
}
struct ReceiverState {
    bool answered = false;
    int misses = 0, backoffs = 0;
    ULONGLONG firstMiss = 0, nextTry = 0;
};
constexpr int kMissesBeforeBackoff = 3;
constexpr ULONGLONG kBackoffAfterMs = 5 * 60 * 1000;
constexpr ULONGLONG kFirstBackoffMs = 5 * 60 * 1000;
constexpr ULONGLONG kMaxBackoffMs = 60 * 60 * 1000;
struct MouseId {
    USHORT vid, pid;
    bool cable;
};
const MouseId kSc580[] = { { 0x088D, 0x062E, true }, { 0x089D, 0x062F, false } };
constexpr BYTE kScGetInfo = 0x30;
constexpr BYTE kScOk = 0, kScBusy = 1, kScOffline = 2, kScDataError = 3;
constexpr int kScDeadlineMs = 1000;
constexpr int kScResendMs = 250;
enum class ScResult { Ok, Offline, Failed };
ScResult Sc580Info(HidDev& d, std::vector<BYTE>& data) {
    std::vector<BYTE> req(33, 0);
    req[1] = kScGetInfo;
    req[3] = 0x01;
    const ULONGLONG end = GetTickCount64() + kScDeadlineMs;
    auto left = [&] { return (int)std::max<LONGLONG>((LONGLONG)end - (LONGLONG)GetTickCount64(), 0); };
    d.Flush();
    std::vector<BYTE> r;
    while (left() > 0) {
        if (!d.Write(req)) return ScResult::Failed;
        ULONGLONG resendAt = GetTickCount64() + kScResendMs;
        bool resend = false;
        while (!resend) {
            int wait = (int)std::min<LONGLONG>((LONGLONG)resendAt - (LONGLONG)GetTickCount64(), left());
            if (wait <= 0) break;
            ULONGLONG before = GetTickCount64();
            int n = d.Read(r, wait);
            if (n < 0 && (int)(GetTickCount64() - before) + 20 < wait) return ScResult::Failed;
            if (n < 32) continue;
            if (r[0] == 0xD1 || r[0] == 0xD2) continue;
            if (r[0] != kScGetInfo) {
                resend = true;
                continue;
            }
            switch (r[1]) {
            case kScOk:
                if (r[31] != SumRange(r, 4, 31)) continue;
                data.assign(r.begin() + 4, r.begin() + 31);
                return ScResult::Ok;
            case kScOffline:
                return ScResult::Offline;
            case kScBusy:
                Sleep((DWORD)std::min(300, left()));
                resend = true;
                break;
            case kScDataError:
            default:
                resend = true;
                break;
            }
        }
    }
    return ScResult::Failed;
}
void PollSc580(PollContext& ctx) {
    const std::wstring key = L"aula:sc580";
    for (const auto& m : kSc580) {
        if (ctx.IsClaimed(m.vid, m.pid)) continue;
        bool listed = false;
        for (const auto& o : ctx.out) listed |= o.key == key;
        if (listed) {
            ctx.Claim(m.vid, m.pid);
            continue;
        }
        for (const HidColl* c : ctx.Find(m.vid, m.pid, [](const HidColl& c) {
                 return c.page() == 0xFF02 && c.usage() == 0x0000 && c.outLen() >= 33 && c.inLen() >= 33;
             })) {
            HidDev d;
            if (!d.Open(*c)) continue;
            std::vector<BYTE> data;
            ScResult res = Sc580Info(d, data);
            if (res == ScResult::Failed) continue;
            ctx.Claim(m.vid, m.pid);
            bool offline = res == ScResult::Offline || data[10] == 0;
            if (!offline && data[9] > 100) break;
            DeviceStatus s;
            s.key = key;
            s.name = L"AULA SC580";
            s.kind = DeviceKind::Mouse;
            s.via = m.cable ? L"USB cable" : L"2.4 GHz receiver";
            if (offline) {
                s.asleep = true;
            } else if (data[8] == 1) {
                s.charging = true;
            } else {
                s.percent = data[9];
            }
            s.graceSec = 1800;
            ctx.out.push_back(s);
            break;
        }
    }
}
}
void PollAula(PollContext& ctx) {
    PollSc580(ctx);
    static ReceiverState states[std::size(kReceivers)];
    for (size_t i = 0; i < std::size(kReceivers); i++) {
        USHORT vid = kReceivers[i].vid, pid = kReceivers[i].pid;
        ReceiverState& st = states[i];
        if (ctx.Find(vid, pid, [](const HidColl&) { return true; }).empty()) st = ReceiverState();
        if (!st.answered && ctx.SeenBefore(L"aula:" + Hex4(vid) + L":" + Hex4(pid))) st.answered = true;
        if (ctx.IsClaimed(vid, pid)) continue;
        if (!st.answered && st.nextTry && GetTickCount64() < st.nextTry) continue;
        bool tried = false, answered = false;
        if (IsAppleId(vid, pid) && !HasMchoseLayout(ctx, vid, pid)) continue;
        for (const HidColl* c : ctx.Find(vid, pid, IsByCollection)) {
            HidDev d;
            if (!d.Open(*c)) continue;
            std::wstring product = HidProduct(*c);
            bool generic = product.find(L"2.4G Wireless Receiver") != std::wstring::npos ||
                           product.find(L"MCHOSE 2.4G Wireless") != std::wstring::npos;
            const wchar_t* model = generic || IsAppleId(vid, pid) ? IdentifyModel(d) : nullptr;
            bool mchose = vid == 0x41E4 || IsAppleId(vid, pid) || model != nullptr;
            std::vector<BYTE> r;
            tried = true;
            if (!Exchange(d, 0x4A, r, 4000)) continue;
            int level = r[5];
            if (level < 1 || level > 100) continue;
            answered = true;
            DeviceStatus s;
            s.key = L"aula:" + Hex4(vid) + L":" + Hex4(pid);
            if (model)
                s.name = model;
            else if (IsAppleId(vid, pid) && !generic && !product.empty())
                s.name = product;
            else
                s.name = mchose ? L"MCHOSE wireless keyboard" : L"AULA wireless keyboard";
            s.kind = DeviceKind::Keyboard;
            s.via = L"2.4 GHz receiver";
            s.percent = level;
            s.charging = (r[6] >> 4) == 1;
            s.graceSec = 1800;
            ctx.Add(s, vid, pid);
            break;
        }
        if (answered) {
            st.answered = true;
        } else if (tried && !st.answered) {
            ULONGLONG now = GetTickCount64();
            if (!st.misses++) st.firstMiss = now;
            if (st.misses >= kMissesBeforeBackoff && now - st.firstMiss >= kBackoffAfterMs) {
                int doublings = std::min(st.backoffs++, 4);
                st.nextTry = now + std::min(kFirstBackoffMs << doublings, kMaxBackoffMs);
            }
        }
    }
    for (auto [vid, pid] : ctx.Products(0x372E)) {
        if (pid != 0x106C) continue;
        for (const HidColl* c : ctx.Find(vid, pid, [](const HidColl& c) {
                 return c.page() == 0xFF60 && c.usage() == 0x0061 && c.outLen() >= 20 && c.inLen() >= 20;
             })) {
            HidDev d;
            if (!d.Open(*c)) continue;
            int level = -1;
            bool charging = false;
            if (!QueryHeroBattery(d, level, charging)) continue;
            DeviceStatus s;
            s.key = L"aula:" + Hex4(vid) + L":" + Hex4(pid);
            s.name = L"AULA wireless keyboard";
            s.kind = DeviceKind::Keyboard;
            s.via = L"2.4 GHz receiver";
            s.percent = level;
            s.charging = charging;
            ctx.Add(s, vid, pid);
            break;
        }
    }
}
