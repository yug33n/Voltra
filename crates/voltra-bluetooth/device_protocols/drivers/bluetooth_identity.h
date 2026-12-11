#pragma once
#include "../devices.h"
#include <vector>
inline bool IsDuplicateBluetoothDevice(const DeviceStatus& candidate, const std::vector<DeviceStatus>& existing) {
    for (const auto& other : existing) {
        if (other.key == candidate.key) return true;
        if (other.key.rfind(L"bt:", 0) != 0 && other.name == candidate.name) return true;
    }
    return false;
}
inline bool StaleVendorRowFor(const DeviceStatus& existing, const DeviceStatus& candidate) {
    return existing.key != candidate.key && existing.key.rfind(L"bt:", 0) != 0 &&
           existing.name == candidate.name && existing.asleep && existing.percent < 0;
}
