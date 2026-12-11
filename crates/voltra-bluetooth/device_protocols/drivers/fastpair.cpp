#include "drivers.h"
#include "ble_adverts.h"
#include <map>
namespace {
SRWLOCK g_lock = SRWLOCK_INIT;
std::map<UINT64, FastPairBattery> g_battery;
int Component(BYTE b, bool& charging) {
    int level = b & 0x7F;
    charging = level <= 100 && (b & 0x80) != 0;
    return level <= 100 ? level : -1;
}
bool Parse(const BYTE* d, UINT32 n, FastPairBattery& out) {
    if (n < 2 || d[0] != 0x00) return false;
    for (UINT32 i = 1; i < n;) {
        UINT32 len = d[i] >> 4, type = d[i] & 0x0F;
        if (i + 1 + len > n) return false;
        if ((type == 3 || type == 4) && len >= 1) {
            out.left = Component(d[i + 1], out.leftChg);
            if (len >= 2) out.right = Component(d[i + 2], out.rightChg);
            if (len >= 3) out.box = Component(d[i + 3], out.boxChg);
            return out.left >= 0 || out.right >= 0 || out.box >= 0;
        }
        i += 1 + len;
    }
    return false;
}
}
void FastPairOnAdvert(UINT64 addr, const BYTE* data, UINT32 len) {
    FastPairBattery b;
    if (!Parse(data, len, b)) return;
    b.tick = GetTickCount64();
    AcquireSRWLockExclusive(&g_lock);
    g_battery[addr] = b;
    ReleaseSRWLockExclusive(&g_lock);
}
bool FastPairLookup(UINT64 addr, FastPairBattery& out) {
    ULONGLONG now = GetTickCount64();
    AcquireSRWLockShared(&g_lock);
    auto it = g_battery.find(addr);
    bool ok = it != g_battery.end() && now - it->second.tick < 5 * 60 * 1000;
    if (ok) out = it->second;
    ReleaseSRWLockShared(&g_lock);
    return ok;
}
