#include <winrt/Windows.Foundation.Collections.h>
#include <winrt/Windows.Devices.Bluetooth.Advertisement.h>
#include <winrt/Windows.Storage.Streams.h>
#include <mutex>
#include <map>
#include <chrono>
using namespace winrt::Windows::Devices::Bluetooth::Advertisement;
using Clock = std::chrono::steady_clock;
namespace {
struct State {
    std::mutex lock;
    BluetoothLEAdvertisementWatcher watcher{nullptr};
    std::map<unsigned, std::map<uint64_t, std::pair<Clock::time_point,int>>> samples;
};
}
extern "C" int apple_sample(unsigned model, bool enable) noexcept {
    try {
        static auto s = new State;
        std::lock_guard guard(s->lock);
        if (!enable) {
            if (s->watcher) s->watcher.Stop();
            s->samples.clear();
            return -1;
        }
        if (!s->watcher) {
            winrt::init_apartment();
            BluetoothLEAdvertisementWatcher watcher;
            watcher.Received([](auto const&, BluetoothLEAdvertisementReceivedEventArgs const& event) noexcept {
                try {
                    if (event.RawSignalStrengthInDBm() < -75) return;
                    for (auto const& data : event.Advertisement().ManufacturerData()) {
                        if (data.CompanyId()!=76 || data.Data().Length()<25) continue;
                        auto reader = winrt::Windows::Storage::Streams::DataReader::FromBuffer(data.Data());
                        uint8_t bytes[25];
                        reader.ReadBytes(bytes);
                        if (bytes[0]!=7 || (bytes[1]!=23 && bytes[1]!=25)) continue;
                        auto model = bytes[3] | (bytes[4]<<8);
                        auto addr = event.BluetoothAddress();
                        std::lock_guard guard(s->lock);
                        s->samples[model][addr] = {Clock::now(),bytes[6]};
                    }
                } catch (...) {}
            });
            s->watcher = watcher;
        }
        if (s->watcher.Status()!=BluetoothLEAdvertisementWatcherStatus::Started) s->watcher.Start();
        auto& seen = s->samples[model];
        for(auto it=seen.begin();it!=seen.end();)
            if(Clock::now()-it->second.first > std::chrono::seconds(90)) it=seen.erase(it);
            else ++it;
        if (s->watcher.Status()!=BluetoothLEAdvertisementWatcherStatus::Started) return -2;
        if (seen.size()>1) return -3;
        return seen.empty() ? -1 : seen.begin()->second.second;
    } catch (...) { return winrt::to_hresult(); }
}
