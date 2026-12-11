#include "drivers.h"
static bool TogranQuery(HidDev& dev, BYTE slot, BYTE len, BYTE cls, BYTE cmd, std::vector<BYTE>& r) {
    std::vector<BYTE> req(65, 0);
    req[0] = 0x0A;
    req[1] = (BYTE)(slot << 4);
    req[2] = len;
    req[3] = cls;
    req[4] = cmd;
    if (!dev.SetFeature(req)) return false;
    for (int tries = 0; tries < 15; tries++) {
        Sleep(30);
        if (!dev.GetFeature(0x0A, r) || r.size() < 11) return false;
        if ((r[1] & 0x0F) == 2 && r[3] == cls && r[4] == cmd) return true;
    }
    return false;
}
static void AddTogranBattery(PollContext& ctx, HidDev& dev, BYTE slot, USHORT pid, USHORT devicePid) {
    std::vector<BYTE> b;
    if (!TogranQuery(dev, slot, 4, 0x07, 0x80, b)) return;
    BYTE maxLevel = b[9] ? b[9] : 100;
    if (b[8] > maxLevel) return;
    DeviceStatus s;
    USHORT stablePid = (devicePid == 0x0046 && pid == 0x0046) ? 0x0042 : pid;
    s.key = L"dareu:260D:" + Hex4(stablePid) + (stablePid == devicePid ? L"" : L":" + Hex4(devicePid));
    s.name = devicePid == 0x1148   ? L"DAREU A980 Pro"
             : devicePid == 0x0046 ? L"DAREU EK75 Pro"
                                   : L"DAREU " + Hex4(devicePid);
    s.kind = devicePid == 0x0046 ? DeviceKind::Keyboard : DeviceKind::Mouse;
    s.via = slot ? L"2.4 GHz receiver" : L"USB cable";
    s.percent = (int)b[8] * 100 / maxLevel;
    s.charging = b[7] == 1;
    ctx.Add(s, 0x260D, pid);
    if (devicePid == 0x0046 && pid == 0x0046) ctx.Claim(0x260D, 0x0042);
}
static void PollDareuTogran(PollContext& ctx) {
    for (USHORT pid : { USHORT(0x1131), USHORT(0x0046), USHORT(0x0042), USHORT(0x1148) }) {
        if (ctx.IsClaimed(0x260D, pid)) continue;
        auto colls = ctx.Find(0x260D, pid, [](const HidColl& c) {
            return c.page() == 0x000C && c.usage() == 1 && c.featLen() == 65;
        });
        if (colls.size() != 1) continue;
        HidDev dev;
        if (!dev.OpenFeatureOnly(*colls[0])) continue;
        if (pid == 0x1148 || pid == 0x0046) {
            AddTogranBattery(ctx, dev, 0, pid, pid);
            continue;
        }
        std::vector<BYTE> r;
        if (!TogranQuery(dev, 0, 6, 0x00, 0xA0, r)) continue;
        int count = r[7];
        for (int slot = 1; slot <= count && slot <= 5; slot++) {
            const BYTE* e = &r[8 + (slot - 1) * 3];
            if (e[0]) AddTogranBattery(ctx, dev, (BYTE)slot, pid, (USHORT)((e[1] << 8) | e[2]));
        }
    }
}
namespace {
void PollDareuA84(PollContext& ctx) {
    const USHORT vid = 0x260D, pid = 0x0022;
    if (ctx.IsClaimed(vid, pid)) return;
    auto colls = ctx.Find(vid, pid, [](const HidColl& c) {
        return c.iface == 0 && c.page() == 0x01 && c.usage() == 0x06 && c.featLen() == 65;
    });
    if (colls.size() != 1) return;
    HidDev d;
    if (!d.OpenFeatureOnly(*colls[0])) return;
    std::vector<BYTE> req(65, 0), r;
    req[1] = 0x04;
    req[2] = 0xF6;
    if (!d.SetFeature(req)) return;
    Sleep(10);
    for (int i = 0; i < 3; i++) {
        d.GetFeature(0, r);
        Sleep(10);
    }
    for (int i = 0; i < 3; i++) {
        if (i) Sleep(10);
        if (!d.GetFeature(0, r) || r.size() < 16 || r[15] == 0) continue;
        if (r[5] > 100) return;
        DeviceStatus s;
        s.key = L"dareu:" + Hex4(vid) + L":" + Hex4(pid);
        s.name = L"DAREU A84";
        s.kind = DeviceKind::Keyboard;
        s.via = L"HID";
        s.percent = r[5];
        ctx.Add(s, vid, pid);
        return;
    }
}
void PollDareuA950Wing(PollContext& ctx) {
    const USHORT vid = 0x260D;
    const USHORT kCablePid = 0x1196;
    const USHORT kReceiverPid = 0x1154;
    for (USHORT pid : { kCablePid, kReceiverPid }) {
        if (ctx.IsClaimed(vid, pid)) continue;
        auto colls = ctx.Find(vid, pid, [](const HidColl& c) {
            return c.iface == 1 && c.page() == 0xFF02 && c.usage() == 2 && c.inLen() == 17 && c.outLen() == 17;
        });
        if (colls.size() != 1) continue;
        HidDev dev;
        if (!dev.Open(*colls[0])) continue;
        std::vector<BYTE> req(17, 0), r;
        req[0] = 0x08;
        req[1] = 0x04;
        req[16] = 0x49;
        dev.Flush();
        if (!dev.Write(req)) continue;
        ULONGLONG end = GetTickCount64() + 1000;
        for (int reports = 0; reports < 32; reports++) {
            int left = (int)((LONGLONG)end - (LONGLONG)GetTickCount64());
            if (left <= 0 || dev.Read(r, left) < 0) break;
            if (r.size() != 17 || r[0] != 0x08 || r[1] != 0x04 || r[6] > 100) continue;
            BYTE sum = 0;
            for (BYTE b : r) sum += b;
            if (sum != 0x55) continue;
            DeviceStatus s;
            s.key = L"dareu:260D:" + Hex4(kReceiverPid);
            s.name = L"DAREU A950 Wing";
            s.kind = DeviceKind::Mouse;
            s.via = pid == kCablePid ? L"USB cable" : L"2.4 GHz receiver";
            s.percent = r[6];
            s.charging = r[7] != 0;
            s.millivolts = (r[8] << 8) | r[9];
            s.graceSec = 1800;
            ctx.Add(s, vid, pid);
            if (pid == kCablePid) ctx.Claim(vid, kReceiverPid);
            break;
        }
    }
}
}
void PollDareu(PollContext& ctx) {
    PollDareuTogran(ctx);
    PollDareuA84(ctx);
    PollDareuA950Wing(ctx);
    const USHORT vid = 0x260D;
    bool em901xRead = false;
    for (USHORT pid : { USHORT(0x1090), USHORT(0x1074), USHORT(0x1125) }) {
        if (ctx.IsClaimed(vid, pid) || (em901xRead && pid == 0x1074)) continue;
        auto inputs = ctx.Find(vid, pid, [](const HidColl& c) {
            return c.iface == 1 && c.page() == 0xFF01 && c.usage() == 0 && c.inLen() == 17;
        });
        auto features = ctx.Find(vid, pid, [](const HidColl& c) {
            return c.iface == 1 && c.page() == 0xFF02 && c.usage() == 2 && c.featLen() == 17;
        });
        if (inputs.size() != 1 || features.size() != 1) continue;
        HidDev input, feature;
        if (!input.Open(*inputs[0]) || !feature.OpenFeatureOnly(*features[0])) continue;
        std::vector<BYTE> req(17, 0), r;
        req[0] = 0x08;
        req[1] = 0x04;
        req[16] = 0x49;
        input.Flush();
        if (!feature.SetFeature(req)) continue;
        ULONGLONG end = GetTickCount64() + 1000;
        for (int reports = 0; reports < 32; reports++) {
            int left = (int)((LONGLONG)end - (LONGLONG)GetTickCount64());
            if (left <= 0 || input.Read(r, left) < 0) break;
            if (r.size() != 17 || r[0] != 0x09 || r[1] != 0x04 || r[2] != 0 || r[6] > 100) continue;
            DeviceStatus s;
            s.key = L"dareu:" + Hex4(vid) + L":" + Hex4(pid);
            s.name = pid == 0x1125 ? L"Sharkoon Skiller SGM50W" : L"DAREU EM901X";
            s.kind = DeviceKind::Mouse;
            s.via = pid == 0x1090 ? L"USB cable" : L"2.4 GHz receiver";
            s.percent = r[6];
            s.charging = r[7] != 0;
            ctx.Add(s, vid, pid);
            em901xRead = pid != 0x1125;
            break;
        }
    }
}
