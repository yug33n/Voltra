#pragma once
#include <string>
#include <vector>
enum class DeviceKind { Other, Mouse, Headset, Keyboard, Gamepad, Phone, Microphone, Speaker };
struct DeviceStatus {
    std::wstring key;
    std::wstring name;
    std::wstring via;
    DeviceKind kind = DeviceKind::Other;
    int  percent    = -1;
    std::wstring detail;
    std::wstring levelText;
    std::wstring note;
    bool charging   = false;
    bool full       = false;
    bool asleep     = false;
    bool connected  = true;
    int  millivolts = 0;
    int  graceSec   = 0;
    unsigned short vid = 0;
};
std::vector<DeviceStatus> PollAllDevices();
std::wstring DumpHidCollections();
