#include "../device_protocols/drivers/drivers.h"
#include <algorithm>
#include <objbase.h>
const wchar_t* T(const wchar_t* text) { return text; }
using Emit = void (*)(void*,const wchar_t*,const wchar_t*,const wchar_t*,int,int,bool,bool);
extern "C" int poll_accessories(void* out, Emit emit) noexcept {
    const auto hr = CoInitializeEx(nullptr,COINIT_MULTITHREADED);
    int result=0;
    try {
        PollContext ctx;
        ctx.colls=EnumHid();
        // Keep dedicated pointing devices and AJ159 on Voltra's existing path.
        std::set<std::pair<USHORT,USHORT>> mice, keyboards;
        for(auto& c:ctx.colls) {
            if(c.page()==1 && c.usage()==2) mice.emplace(c.vid,c.pid);
            if(c.page()==1 && c.usage()==6) keyboards.emplace(c.vid,c.pid);
        }
        std::erase_if(ctx.colls,[&](auto& c){
            auto id=std::make_pair(c.vid,c.pid);
            return (c.vid==0x3151 && c.pid==0x402c) ||
                (mice.count(id) && !keyboards.count(id));
        });
        PollGlorious(ctx);
        PollAula(ctx);
        PollAulaHeadset(ctx);
        PollDareu(ctx);
        PollAtkSerial(ctx);
        PollAtkMercury(ctx);
        PollAtkKeyboard(ctx);
        PollKeychron(ctx);
        PollCherry(ctx);
        PollNuphy(ctx);
        PollWobkey(ctx);
        PollNuphyHalo96(ctx);
        PollRongyuan(ctx);
        PollVgnClient(ctx);
        PollSonix(ctx);
        PollViaDongle(ctx);
        PollSemico(ctx);
        PollAjazzAk992(ctx);
        PollSonyInzone(ctx);
        PollPlayStationLink(ctx);
        PollFractal(ctx);
        PollJabra(ctx);
        PollJbl(ctx);
        PollRog(ctx);
        PollMchoseModern(ctx);
        PollMchoseHeadset(ctx);
        PollMchoseV9Pro(ctx);
        PollVgn(ctx);
        PollMchoseKeyboard(ctx);
        PollRazerHeadsets(ctx);
        PollBarracudaPro(ctx);
        PollHyperX(ctx);
        PollLogitechG435(ctx);
        PollAstro(ctx);
        PollLogitech(ctx);
        PollRazer(ctx);
        PollSteelSeriesElite(ctx);
        PollSteelSeries(ctx);
        PollAudeze(ctx);
        PollEndorfy(ctx);
        PollTurtleBeach(ctx);
        PollAkg(ctx);
        PollPlantronics(ctx);
        PollCorsair(ctx);
        PollAirPods(ctx);
        PollGalaxyBuds(ctx);
        PollNothingEar(ctx);
        PollSonyHeadphones(ctx);
        PollSoundcore(ctx);
        PollMoondrop(ctx);
        PollDarkrim(ctx);
        PollAlienware(ctx);
        PollHeadsetControl(ctx);
        PollBluetooth(ctx);
        PollGenericHid(ctx);
        PollXInput(ctx);
        for(auto& d:ctx.out) {
            if(!d.connected || d.asleep || (d.kind!=DeviceKind::Headset && d.kind!=DeviceKind::Keyboard)) continue;
            emit(out,d.key.c_str(),d.name.c_str(),d.via.c_str(),d.kind==DeviceKind::Keyboard,d.percent,d.charging,d.full);
        }
    } catch(...) {result=-1;}
    if(SUCCEEDED(hr)) CoUninitialize();
    return result;
}
