#pragma once
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>
namespace Rawm {
constexpr std::uint8_t kCmdQuery = 0x01, kCmdQueryResult = 0x02, kCmdNotify = 0x0B, kCmdPing = 0x0E;
constexpr std::uint8_t kNotifyBattery = 0x17;
constexpr std::uint8_t kOsPc = 0x03;
constexpr int kNoChannel = -1;
inline std::vector<std::uint8_t> Packet(const std::vector<std::uint8_t>& event, int channel = kNoChannel) {
    std::vector<std::uint8_t> p{ 0x00 };
    if (channel >= 0) p.push_back((std::uint8_t)(0xC0 | (channel & 0x3F)));
    p.push_back((std::uint8_t)(0x80 | (event.size() & 0x3F)));
    p.insert(p.end(), event.begin(), event.end());
    return p;
}
inline std::vector<std::uint8_t> QueryEvent(std::uint64_t unixSeconds) {
    std::vector<std::uint8_t> e{ kCmdQuery, 0, kOsPc, 0, 0 };
    for (int i = 0; i < 8; i++) e.push_back((std::uint8_t)(unixSeconds >> (8 * i)));
    e[1] = (std::uint8_t)e.size();
    return e;
}
inline std::vector<std::uint8_t> PingEvent() { return { kCmdPing, 4, 0, 0 }; }
struct Status {
    bool haveInfo = false;
    std::string json;
    int percent = -1;
    bool charging = false;
};
inline bool JsonInt(const std::string& json, const char* key, long& out) {
    std::string k = std::string("\"") + key + "\":";
    size_t p = json.find(k);
    if (p == std::string::npos) return false;
    const char* s = json.c_str() + p + k.size();
    char* end = nullptr;
    long v = std::strtol(s, &end, 10);
    if (end == s) return false;
    out = v;
    return true;
}
inline std::string JsonString(const std::string& json, const char* key) {
    std::string k = std::string("\"") + key + "\":\"";
    size_t p = json.find(k);
    if (p == std::string::npos) return {};
    p += k.size();
    size_t e = json.find('"', p);
    return e == std::string::npos ? std::string() : json.substr(p, e - p);
}
class Stream {
public:
    void Append(const std::uint8_t* data, size_t size) {
        buf_.insert(buf_.end(), data, data + size);
        if (buf_.size() > 8192) buf_.erase(buf_.begin(), buf_.end() - 4096);
        Parse();
    }
    const Status& status() const { return st_; }
private:
    void Parse() {
        size_t o = 0;
        while (o + 6 <= buf_.size()) {
            if (!(buf_[o] == 0xFF && buf_[o + 1] == 0xFF && buf_[o + 2] == 0xFF && buf_[o + 3] == 0xFF)) {
                o++;
                continue;
            }
            size_t h = o + 4;
            unsigned cmd = buf_[h] & 0x0F;
            size_t len = ((buf_[h] << 4) & 0xF00) | buf_[h + 1];
            if (len < 2) { o = h; continue; }
            if (h + len > buf_.size()) break;
            const std::uint8_t* body = buf_.data() + h + 2;
            size_t n = len - 2;
            if (cmd == kCmdQueryResult) OnInfo(body, n);
            else if (cmd == kCmdNotify && n >= 3 && body[0] == kNotifyBattery && body[1] <= 100) {
                st_.percent = body[1];
                st_.charging = body[2] == 1;
            }
            o = h + len;
        }
        buf_.erase(buf_.begin(), buf_.begin() + o);
    }
    void OnInfo(const std::uint8_t* body, size_t n) {
        std::string s(reinterpret_cast<const char*>(body), n);
        size_t z = s.find('\0');
        if (z != std::string::npos) s.resize(z);
        if (s.empty() || s.front() != '{') return;
        st_.haveInfo = true;
        st_.json = s;
        long v;
        if (JsonInt(s, "battery", v) && v >= 0 && v <= 100) st_.percent = (int)v;
        if (JsonInt(s, "chr", v)) st_.charging = v == 1;
    }
    std::vector<std::uint8_t> buf_;
    Status st_;
};
struct Link {
    Stream direct;
    Stream channel0;
    void Feed(const std::uint8_t* r, size_t size) {
        if (!size) return;
        Stream* s = &direct;
        if ((r[0] & 0xC0) == 0xC0) {
            if ((r[0] & 0x3F) != 0) return;
            s = &channel0;
            r++;
            size--;
            if (!size) return;
        }
        if ((r[0] & 0xC0) != 0x80) return;
        size_t n = r[0] & 0x3F;
        if (n > size - 1) n = size - 1;
        s->Append(r + 1, n);
    }
};
}
