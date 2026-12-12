// SPDX-License-Identifier: MIT
// Read endpoint and session metadata and meter peaks only. No samples or writes.
#define NOMINMAX
#include <windows.h>
#include <mmdeviceapi.h>
#include <audiopolicy.h>
#include <endpointvolume.h>
#include <wrl/client.h>
#include <cstdio>
#include <algorithm>
#include <vector>
using Microsoft::WRL::ComPtr;
struct Row {
    DWORD id{};
    int state{};
    float level{}, peak{};
    BOOL muted{};
    ComPtr<IAudioMeterInformation> meter;
};
static HRESULT inspect() {
    ComPtr<IMMDeviceEnumerator> enumerator;
    HRESULT hr=CoCreateInstance(__uuidof(MMDeviceEnumerator),nullptr,CLSCTX_ALL,IID_PPV_ARGS(&enumerator));
    if (FAILED(hr)) return hr;
    ComPtr<IMMDevice> device;
    hr=enumerator->GetDefaultAudioEndpoint(eRender,eMultimedia,&device);
    if (FAILED(hr)) return hr;
    ComPtr<IAudioEndpointVolume> endpoint;
    hr=device->Activate(__uuidof(IAudioEndpointVolume),CLSCTX_ALL,nullptr,&endpoint);
    if (FAILED(hr)) return hr;
    BOOL mute=FALSE; float level=0;
    if (SUCCEEDED(endpoint->GetMute(&mute)) && SUCCEEDED(endpoint->GetMasterVolumeLevelScalar(&level)))
        printf("Default render volume %.0f%%, muted=%d\n",100*level,mute);
    ComPtr<IAudioSessionManager2> manager;
    hr=device->Activate(__uuidof(IAudioSessionManager2),CLSCTX_ALL,nullptr,&manager);
    if (FAILED(hr)) return hr;
    ComPtr<IAudioSessionEnumerator> sessions;
    hr=manager->GetSessionEnumerator(&sessions);
    if (FAILED(hr)) return hr;
    int count=0;
    hr=sessions->GetCount(&count);
    if (FAILED(hr)) return hr;
    std::vector<Row> rows;
    for (int i=0;i<count;i++) {
        ComPtr<IAudioSessionControl> session;
        ComPtr<IAudioSessionControl2> details;
        ComPtr<ISimpleAudioVolume> volume;
        AudioSessionState state;
        Row row;
        if (FAILED(sessions->GetSession(i,&session)) || FAILED(session.As(&details)) ||
            FAILED(session.As(&volume)) || FAILED(session->GetState(&state)) ||
            FAILED(details->GetProcessId(&row.id)) || FAILED(volume->GetMasterVolume(&row.level)) ||
            FAILED(volume->GetMute(&row.muted))) continue;
        row.state=state;
        session.As(&row.meter);
        rows.push_back(row);
    }
    for (int i=0;i<20;i++) {
        for(auto& row:rows) {
            float sample;
            if(row.meter && SUCCEEDED(row.meter->GetPeakValue(&sample)))
                row.peak=std::max(sample,row.peak);
        }
        Sleep(50);
    }
    for (auto& row:rows) {
        printf("PID=%lu active=%d volume=%.0f%% mute=%d peak=%.5f\n",row.id,
            row.state==AudioSessionStateActive,row.level*100,row.muted,row.meter ? row.peak : -1.0f);
    }
    return S_OK;
}
int main() {
    if (FAILED(CoInitializeEx(nullptr,COINIT_MULTITHREADED))) return 2;
    auto hr=inspect();
    CoUninitialize();
    if (FAILED(hr)) printf("Windows mixer query failed 0x%08lx\n", static_cast<unsigned long>(hr));
    return FAILED(hr) ? 1 : 0;
}
