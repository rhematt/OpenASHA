// SPDX-License-Identifier: MIT
// Hold mute on the selected built-in speakers only. Standard-user stdin closes on parent exit.
#define UNICODE
#define _UNICODE
#include <windows.h>
#include <initguid.h>
#include <mmdeviceapi.h>
#include <endpointvolume.h>
#include <audiopolicy.h>
#include <algorithm>
#include <cmath>
#include <string>
#pragma comment(lib,"user32.lib")
#include <wrl/client.h>
#include <cstdio>
#include <cwchar>
#pragma comment(lib,"ole32.lib")
#pragma comment(lib,"uuid.lib")
using Microsoft::WRL::ComPtr;

static void check(HRESULT hr) { if (FAILED(hr)) throw hr; }

static std::wstring endpointId(IMMDevice* device) {
    LPWSTR id=nullptr;
    check(device->GetId(&id));
    std::wstring result(id);
    CoTaskMemFree(id);
    return result;
}

static bool speakers(IMMDeviceEnumerator* host, ComPtr<IMMDevice>& device) {
    check(host->GetDefaultAudioEndpoint(eRender,eMultimedia,&device));
    ComPtr<IPropertyStore> properties;
    check(device->OpenPropertyStore(STGM_READ,&properties));
    PROPVARIANT form{};
    check(properties->GetValue(PKEY_AudioEndpoint_FormFactor,&form));
    const bool speaker=form.vt==VT_UI4 && form.ulVal==Speakers;
    PropVariantClear(&form);
    return speaker;
}
// Only touch our own silent mixer session. The app watches this slider even
// when minimised. No keyboard hooks or changes to another program's settings.
static ComPtr<ISimpleAudioVolume> listenerVolume(IMMDevice* device) {
    wchar_t path[32768]{};
    if (!GetModuleFileNameW(nullptr,path,_countof(path))) return {};
    std::wstring root(path);
    root.resize(root.find_last_of(L"\\"));
    root.resize(root.find_last_of(L"\\")+1);
    const std::wstring expected=root+L"OpenASHA.exe";
    ComPtr<IAudioSessionManager2> manager;
    if (FAILED(device->Activate(__uuidof(IAudioSessionManager2),CLSCTX_ALL,nullptr,&manager))) return {};
    ComPtr<IAudioSessionEnumerator> sessions;
    if (FAILED(manager->GetSessionEnumerator(&sessions))) return {};
    int count=0;
    if (FAILED(sessions->GetCount(&count))) return {};
    for (int i=0;i<count;++i) {
        ComPtr<IAudioSessionControl> session;
        ComPtr<IAudioSessionControl2> details;
        AudioSessionState state;
        DWORD pid=0;
        if (FAILED(sessions->GetSession(i,&session)) || FAILED(session.As(&details)) ||
            FAILED(session->GetState(&state)) || state!=AudioSessionStateActive ||
            FAILED(details->GetProcessId(&pid)) || !pid) continue;
        HANDLE proc=OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION,FALSE,pid);
        if (!proc) continue;
        DWORD size=_countof(path);
        BOOL found=QueryFullProcessImageNameW(proc,0,path,&size);
        CloseHandle(proc);
        if (!found || _wcsicmp(path,expected.c_str())) continue;
        ComPtr<ISimpleAudioVolume> result;
        if (SUCCEEDED(session.As(&result))) return result;
    }
    return {};
}

struct Buttons {
    ComPtr<ISimpleAudioVolume> slider;
    bool keys[3]{};
    int restore=30;
    explicit Buttons(IMMDevice* device):slider(listenerVolume(device)) {
        if (!slider) {
            fputs("No listener session for volume keys. Use the app slider.\n",stderr);
            return;
        }
        float value=0;
        if (SUCCEEDED(slider->GetMasterVolume(&value)) && value>0.30f)
            slider->SetMasterVolume(0.30f,nullptr);
        for (int i=0;i<3;++i)
            keys[i]=RegisterHotKey(nullptr,101+i,i==0 ? MOD_NOREPEAT : 0,VK_VOLUME_MUTE+i)!=FALSE;
        fprintf(stderr,"Volume controls: mute=%d down=%d up=%d.\n",int(keys[0]),int(keys[1]),int(keys[2]));
        fflush(stderr);
    }
    ~Buttons() {
        for (int i=0;i<3;++i) if (keys[i]) UnregisterHotKey(nullptr,101+i);
    }
    static int change(int level, int delta, int& previous) {
        if (delta==0) {
            if (level==0) return previous;
            previous=level;
            return 0;
        }
        if (level>=70 && delta>0) delta=1;
        return std::clamp(level+delta,0,100);
    }
    void adjust(int delta) {
        float value=0;
        if (!slider || FAILED(slider->GetMasterVolume(&value))) return;
        const int n=change(int(std::lround(value*100)),delta,restore);
        if (SUCCEEDED(slider->SetMasterVolume(float(n)/100.0f,nullptr))) {
            fprintf(stderr,"Hearing aid button level %d%%.\n",n);
            fflush(stderr);
        }
    }
    void pump() {
        MSG msg;
        while (PeekMessageW(&msg,nullptr,WM_HOTKEY,WM_HOTKEY,PM_REMOVE)) {
            if (msg.wParam==101) adjust(0);
            else if (msg.wParam==102) adjust(-2);
            else if (msg.wParam==103) adjust(2);
        }
    }
};
static int run(bool hold) {
    ComPtr<IMMDeviceEnumerator> host;
    check(CoCreateInstance(__uuidof(MMDeviceEnumerator),nullptr,CLSCTX_ALL,IID_PPV_ARGS(&host)));
    ComPtr<IMMDevice> device;
    if (!speakers(host.Get(),device)) {
        puts("Select built-in speakers as the default output first.");
        return 2;
    }
    const auto original=endpointId(device.Get());
    ComPtr<IAudioEndpointVolume> volume;
    check(device->Activate(__uuidof(IAudioEndpointVolume),CLSCTX_ALL,nullptr,
                           reinterpret_cast<void**>(volume.GetAddressOf())));
    BOOL previous=FALSE;
    check(volume->GetMute(&previous));
    if (!hold) {
        printf("Default speaker-type output found. Muted=%d\n",previous);
        return 0;
    }
    if (GetFileType(GetStdHandle(STD_INPUT_HANDLE))!=FILE_TYPE_PIPE) return 3;
    float priorLevel=0;
    check(volume->GetMasterVolumeLevelScalar(&priorLevel));
    Buttons buttons(device.Get());
    if (!previous) check(volume->SetMute(TRUE,nullptr));
    BOOL muted=FALSE;
    if (FAILED(volume->GetMute(&muted)) || !muted) {
        if (!previous) volume->SetMute(FALSE,nullptr);
        return 4;
    }
    printf("MUTED %d\n",previous);
    fflush(stdout);
    HANDLE pipe=GetStdHandle(STD_INPUT_HANDLE);
    bool changed=false;
    ULONGLONG verifyAt=0;
    float lastLevel=priorLevel;
    for (;;) {
        DWORD available=0;
        if (!PeekNamedPipe(pipe,nullptr,0,nullptr,&available,nullptr) || available) break;
        buttons.pump();
        float currentLevel=0;
        if (FAILED(volume->GetMute(&muted)) || FAILED(volume->GetMasterVolumeLevelScalar(&currentLevel))) {
            changed=true; break;
        }
        // Some hardware changes the endpoint directly, bypassing WM_HOTKEY.
        // Reassert mute on this identified speaker only. Never tear down the
        // Bluetooth session just because a volume button changed mute.
        if (!muted) {
            if (FAILED(volume->SetMute(TRUE,nullptr)) ||
                FAILED(volume->GetMute(&muted)) || !muted) { changed=true; break; }
            fputs("Speaker mute reapplied after endpoint change.\n",stderr);
        }
        int steps=int(std::lround((currentLevel-lastLevel)*100));
        if (buttons.slider) {
            float appLevel=0;
            if (SUCCEEDED(buttons.slider->GetMasterVolume(&appLevel))) {
                if (steps!=0) {
                    // A Windows master-slider change is an absolute position.
                    if (SUCCEEDED(buttons.slider->SetMasterVolume(currentLevel,nullptr))) {
                        lastLevel=currentLevel;
                        fprintf(stderr,"Windows master slider %d%%.\n",int(std::lround(lastLevel*100)));
                    }
                } else if (std::fabs(appLevel-currentLevel)>0.005f) {
                    if (SUCCEEDED(volume->SetMasterVolumeLevelScalar(appLevel,nullptr))) {
                        if (FAILED(volume->GetMasterVolumeLevelScalar(&lastLevel))) {changed=true;break;}
                        if (FAILED(volume->GetMute(&muted)) ||
                            (!muted && FAILED(volume->SetMute(TRUE,nullptr)))) { changed=true; break; }
                        muted=TRUE;
                    }
                }
            }
        }
        if (GetTickCount64()>=verifyAt) try {
            verifyAt=GetTickCount64()+150;
            ComPtr<IMMDevice> current;
            if (!speakers(host.Get(),current) || endpointId(current.Get())!=original) { changed=true; break; }
        } catch (...) { changed=true; break; }
        MsgWaitForMultipleObjectsEx(0,nullptr,10,QS_HOTKEY,MWMO_INPUTAVAILABLE);
    }
    if (lastLevel!=priorLevel) check(volume->SetMasterVolumeLevelScalar(priorLevel,nullptr));
    if (!previous && muted && !changed) check(volume->SetMute(FALSE,nullptr));
    return changed ? 5 : 0;
}
int wmain(int argc,wchar_t** argv) {
    if (argc!=2 || (wcscmp(argv[1],L"--check") && wcscmp(argv[1],L"--hold"))) return 2;
    int code=1;
    try {
        check(CoInitializeEx(nullptr,COINIT_MULTITHREADED));
        code=run(!wcscmp(argv[1],L"--hold"));
    } catch (HRESULT hr) { printf("Speaker control failed (0x%08lX)\n",hr); }
    CoUninitialize();
    return code;
}
