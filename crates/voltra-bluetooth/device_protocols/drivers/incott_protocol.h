#pragma once
#include <cstdint>
#include <vector>
namespace incott_protocol {
using Bytes = std::vector<std::uint8_t>;
enum class Layout { Unknown, Packed, Old };
struct Status {
    int percent = -1;
    bool charging = false;
};
inline bool ParseStatusPush(const Bytes& r, Layout& layout, Status& out) {
    if (r.size() < 8 || r[0] != 0x09) return false;
    const std::uint8_t* d = r.data() + 1;
    if (!(d[0] | d[1] | d[2] | d[3] | d[4] | d[5] | d[6])) return false;
    bool packed = (d[0] & 0x7F) <= 100 && (d[1] & 0x0F) <= 6 && (d[1] >> 4) <= 5 && (d[2] & 0x3F) <= 30;
    bool old = d[0] <= 1 && d[1] <= 100 && d[2] <= 5 && d[3] <= 6 && !d[5] && !d[6];
    if (!packed && !old) return false;
    Layout use;
    if (packed != old) {
        use = packed ? Layout::Packed : Layout::Old;
        layout = use;
    } else {
        use = layout != Layout::Unknown ? layout : Layout::Old;
    }
    if (use == Layout::Old) {
        out.charging = d[0] != 0;
        out.percent = d[1];
    } else {
        out.charging = (d[0] & 0x80) != 0;
        out.percent = d[0] & 0x7F;
    }
    return true;
}
inline bool ParseStatusFeature(const Bytes& r, Status& out) {
    if (r.size() < 4 || r[0] != 0x09 || r[1] != 0x89 || (r[2] | r[3]) == 0) return false;
    int pct = r[2] & 0x7F;
    if (pct > 100) return false;
    out.percent = pct;
    out.charging = (r[2] & 0x80) != 0;
    return true;
}
enum class Receiver { Unknown, Other, EightK };
inline Receiver ParseReceiverKind(const Bytes& r) {
    if (r.size() < 5 || r[0] != 0x09 || r[1] != 0x8F || r[2] != 0x01) return Receiver::Unknown;
    return r[4] == 2 ? Receiver::EightK : Receiver::Other;
}
struct Reading {
    bool show = false;
    int percent = -1;
    bool charging = false;
    bool asleep = false;
    bool connected = true;
};
inline Reading Choose(bool cable, Receiver receiver, const Status& push, const Status& feature) {
    Reading out;
    const Status* src = nullptr;
    if (push.percent >= 0) src = &push;
    else if (feature.percent >= 0 && (cable || receiver != Receiver::EightK)) src = &feature;
    if (src) {
        out.show = true;
        out.charging = src->charging;
        out.connected = src == &push || cable || src->percent > 0 || src->charging;
        if (out.connected) out.percent = src->percent;
        return out;
    }
    if (!cable && receiver == Receiver::EightK) {
        out.show = true;
        out.asleep = true;
    }
    return out;
}
}
