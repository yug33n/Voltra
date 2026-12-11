#pragma once
#include <windows.h>
bool EnsureBleWatcher();
void AirPodsOnAdvert(UINT64 addr, int rssi, const BYTE* data, UINT32 len);
void FastPairOnAdvert(UINT64 addr, const BYTE* data, UINT32 len);
struct FastPairBattery {
    int left = -1, right = -1, box = -1;
    bool leftChg = false, rightChg = false, boxChg = false;
    ULONGLONG tick = 0;
};
bool FastPairLookup(UINT64 addr, FastPairBattery& out);
