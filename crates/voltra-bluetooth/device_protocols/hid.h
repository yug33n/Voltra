#pragma once
#include "platform_compat.h"
#ifdef _WIN32
extern "C" {
#include <hidsdi.h>
#include <hidpi.h>
}
#else
struct HIDP_CAPS {
    USHORT UsagePage = 0, Usage = 0;
    USHORT InputReportByteLength = 0;
    USHORT OutputReportByteLength = 0;
    USHORT FeatureReportByteLength = 0;
};
#endif
#include <initializer_list>
#include <string>
#include <vector>
#include "devices.h"
struct HidColl {
    std::wstring path;
    std::wstring product;
    USHORT vid = 0, pid = 0, version = 0;
    int iface = -1;
    HIDP_CAPS caps{};
    USHORT page() const { return caps.UsagePage; }
    USHORT usage() const { return caps.Usage; }
    USHORT inLen() const { return caps.InputReportByteLength; }
    USHORT outLen() const { return caps.OutputReportByteLength; }
    USHORT featLen() const { return caps.FeatureReportByteLength; }
};
std::vector<HidColl> EnumHid();
class HidDev {
public:
    HidDev() = default;
    ~HidDev() { Close(); }
    HidDev(const HidDev&) = delete;
    HidDev& operator=(const HidDev&) = delete;
    bool Open(const HidColl& c);
    bool OpenReadOnly(const HidColl& c);
    bool OpenFeatureOnly(const HidColl& c);
    void Close();
#ifdef _WIN32
    bool ok() const { return h_ != INVALID_HANDLE_VALUE; }
#else
    bool ok() const { return fd_ >= 0; }
#endif
    const HidColl& coll() const { return c_; }
#ifdef _WIN32
    bool HasInputOutputReport(BYTE reportId) const;
#endif
    bool Write(const std::vector<BYTE>& data, int timeoutMs = 500);
    bool Write(std::initializer_list<BYTE> data, int timeoutMs = 500) { return Write(std::vector<BYTE>(data), timeoutMs); }
    int WriteAndRead(const std::vector<BYTE>& data, std::vector<BYTE>& buf, int timeoutMs,
                     bool* writeSucceeded = nullptr);
    int Read(std::vector<BYTE>& buf, int timeoutMs);
    int SetOutputAndRead(const std::vector<BYTE>& data, std::vector<BYTE>& buf, int timeoutMs);
    void Flush();
    bool SetFeature(const std::vector<BYTE>& data);
    bool GetFeature(BYTE reportId, std::vector<BYTE>& out);
    bool GetFeatureByte(BYTE reportId, BYTE& value);
    bool GetInputReport(BYTE reportId, std::vector<BYTE>& out);
private:
#ifdef _WIN32
    HANDLE h_ = INVALID_HANDLE_VALUE;
    bool overlapped_ = false;
#else
    int fd_ = -1;
#endif
    HidColl c_;
};
std::wstring HidProduct(const HidColl& c);
std::wstring Hex4(USHORT v);
int Clamp100(int v);
int MapTo100(int v, int lo, int hi);
int Interpolate(int mv, const int* mvTable, const int* pctTable, int n);
DeviceKind GuessKind(const std::wstring& name);
DeviceKind KindFromCollections(const std::vector<HidColl>& all, USHORT vid, USHORT pid);
