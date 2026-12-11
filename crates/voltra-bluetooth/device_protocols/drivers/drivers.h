#pragma once
#include <set>
#include <utility>
#include <vector>
#include "../devices.h"
#include "../hid.h"
struct PollContext
{
    std::vector<HidColl> colls;
    std::set<std::pair<USHORT, USHORT>> claimed;
    std::set<std::wstring> btContainers;
    std::vector<DeviceStatus> out;
    const std::set<std::wstring>* seenBefore = nullptr;
    bool SeenBefore(const std::wstring &key) const { return seenBefore && seenBefore->count(key) != 0; }
    bool IsClaimed(USHORT vid, USHORT pid) const { return claimed.count({vid, pid}) != 0; }
    void Claim(USHORT vid, USHORT pid) { claimed.insert({vid, pid}); }
    void Add(const DeviceStatus &s, USHORT vid, USHORT pid)
    {
        out.push_back(s);
        if (!out.back().vid) out.back().vid = vid;
        Claim(vid, pid);
    }
    std::wstring StableKey(const std::wstring &base) const
    {
        auto taken = [&](const std::wstring &k) {
            for (const auto &s : out)
                if (s.key == k && s.connected) return true;
            return false;
        };
        if (!taken(base)) return base;
        for (int n = 2;; ++n)
            if (!taken(base + L"#" + std::to_wstring(n))) return base + L"#" + std::to_wstring(n);
    }
    std::vector<std::pair<USHORT, USHORT>> Products(USHORT vid) const
    {
        std::set<std::pair<USHORT, USHORT>> s;
        for (const auto &c : colls)
            if (c.vid == vid && !IsClaimed(c.vid, c.pid))
                s.insert({c.vid, c.pid});
        return {s.begin(), s.end()};
    }
    template <class Pred>
    std::vector<const HidColl *> Find(USHORT vid, USHORT pid, Pred pred) const
    {
        std::vector<const HidColl *> r;
        for (const auto &c : colls)
            if (c.vid == vid && c.pid == pid && pred(c))
                r.push_back(&c);
        return r;
    }
};
const wchar_t *GWolvesModelName(USHORT pid);
bool GWolvesIsCable(USHORT pid);
void PollZebronics(PollContext& ctx);
void PollSinowealthReceiver(PollContext& ctx);
void PollDarkrim(PollContext& ctx);
void PollGlorious(PollContext& ctx);
void PollAula(PollContext& ctx);
void PollEweadn(PollContext& ctx);
void PollAulaMouse(PollContext& ctx);
void PollAulaHeadset(PollContext& ctx);
void PollDareu(PollContext& ctx);
void PollPiao(PollContext& ctx);
void PollZenith(PollContext& ctx);
void PollDarmoshark(PollContext& ctx);
void PollDarmosharkNrf(PollContext& ctx);
void PollAtkSerial(PollContext& ctx);
void PollAtkMercury(PollContext& ctx);
void PollKeychron(PollContext& ctx);
void PollCherry(PollContext& ctx);
void PollNuphy(PollContext& ctx);
void PollWobkey(PollContext& ctx);
void PollNuphyHalo96(PollContext& ctx);
void PollCrociris(PollContext& ctx);
void PollArbiter(PollContext& ctx);
void PollLamzu(PollContext& ctx);
void PollEndgame(PollContext& ctx);
void PollEndgameWe(PollContext& ctx);
void PollAtkKeyboard(PollContext& ctx);
void PollRedragonEvision(PollContext& ctx);
void PollBarracudaPro(PollContext& ctx);
void PollSteelSeriesElite(PollContext& ctx);
void PollAudeze(PollContext& ctx);
void PollEndorfy(PollContext& ctx);
void PollTurtleBeach(PollContext& ctx);
void PollAkg(PollContext& ctx);
void PollNzxt(PollContext& ctx);
void PollPlantronics(PollContext& ctx);
void PollVaxee(PollContext& ctx);
void PollWlmouse(PollContext& ctx);
void PollFinalmouse(PollContext& ctx);
void PollNinjutso(PollContext& ctx);
void PollSprime(PollContext& ctx);
void PollRawm(PollContext& ctx);
void PollRongyuan(PollContext& ctx);
void PollVgnClient(PollContext& ctx);
void PollSonyInzone(PollContext& ctx);
void PollPlayStationLink(PollContext& ctx);
void PollSonix(PollContext& ctx);
void PollViaDongle(PollContext& ctx);
void PollSemico(PollContext& ctx);
void PollAjazzAk992(PollContext& ctx);
void PollFractal(PollContext& ctx);
void PollJabra(PollContext& ctx);
void PollJbl(PollContext& ctx);
void PollRog(PollContext& ctx);
void PollZowie(PollContext& ctx);
void PollRoyalKludge(PollContext& ctx);
void PollMchoseG3(PollContext& ctx);
void PollMsi(PollContext& ctx);
void PollMchoseModern(PollContext& ctx);
void PollMchoseHeadset(PollContext& ctx);
void PollMchoseV9Pro(PollContext& ctx);
void PollVgn(PollContext& ctx);
void PollMchoseKeyboard(PollContext& ctx);
void PollRapoo(PollContext& ctx);
void PollAreson(PollContext& ctx);
void PollMchose(PollContext& ctx);
void PollMchoseA5(PollContext& ctx);
void PollMachenike(PollContext& ctx);
void PollNiceboy(PollContext& ctx);
void PollMiscMice(PollContext& ctx);
void PollRazerHeadsets(PollContext& ctx);
void PollFantech(PollContext& ctx);
void PollRaigor(PollContext& ctx);
std::wstring DumpXentaFrames();
std::wstring DumpAstroFrames();
void PollPulsar(PollContext& ctx);
void PollAtkBitmouse(PollContext& ctx);
void PollChimera(PollContext& ctx);
void PollKysona(PollContext& ctx);
void PollHyperX(PollContext& ctx);
void PollLogitechG435(PollContext& ctx);
void PollAstro(PollContext& ctx);
void PollLogitech(PollContext& ctx);
void PollRazer(PollContext& ctx);
void PollSteelSeries(PollContext& ctx);
void PollCorsair(PollContext& ctx);
void PollCoolerMaster(PollContext& ctx);
void PollPlayStation(PollContext& ctx);
void PollSwitchPro(PollContext& ctx);
void PollSteamController(PollContext& ctx);
void PollGameSir(PollContext& ctx);
void PollFlydigi(PollContext& ctx);
void PollGameSirCyclone(PollContext& ctx);
void PollGameSirSapjoy(PollContext& ctx);
void PollGameSirBle(PollContext& ctx);
void Poll8BitDo(PollContext& ctx);
void PollBeitong(PollContext& ctx);
void PollAirPods(PollContext& ctx);
void PollPhoneLink(PollContext& ctx);
void PollGalaxyBuds(PollContext& ctx);
void PollNothingEar(PollContext& ctx);
void PollSonyHeadphones(PollContext& ctx);
void PollMarshall(PollContext& ctx);
void PollAkko(PollContext& ctx);
void PollSoundcore(PollContext& ctx);
void PollMoondrop(PollContext& ctx);
void PollAlienware(PollContext& ctx);
void PollPressPlayIcarus(PollContext& ctx);
void PollScyrox(PollContext& ctx);
void PollHeadsetControl(PollContext &ctx);
void PollGenericHid(PollContext &ctx);
void PollBluetooth(PollContext &ctx);
void PollXInput(PollContext &ctx);
void PollMaono(PollContext &ctx);
