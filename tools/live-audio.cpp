// SPDX-License-Identifier: MIT
// Process loopback in a regular user process. No microphone and no audio files.
#define UNICODE
#define _UNICODE
#define NOMINMAX
#include <windows.h>
#include <mmdeviceapi.h>
#include <audioclient.h>
#include <audioclientactivationparams.h>
#include <wrl.h>
#include <cstdio>
#include <cwchar>
#include <vector>
#include <algorithm>
#pragma comment(lib,"mmdevapi.lib")
#pragma comment(lib,"ole32.lib")
#pragma comment(lib,"uuid.lib")
using namespace Microsoft::WRL;

static void check(HRESULT result) {
    if (FAILED(result)) throw result;
}

struct Event {
    HANDLE handle = CreateEventW(nullptr,FALSE,FALSE,nullptr);
    Event() { if (!handle) throw HRESULT_FROM_WIN32(GetLastError()); }
    ~Event() { CloseHandle(handle); }
};

class Activated final : public RuntimeClass<RuntimeClassFlags<ClassicCom>,
        IActivateAudioInterfaceCompletionHandler, FtmBase> {
public:
    Event ready;
    HRESULT hr = E_PENDING;
    ComPtr<IAudioClient> client;
    HRESULT STDMETHODCALLTYPE ActivateCompleted(IActivateAudioInterfaceAsyncOperation* op) override {
        HRESULT status = E_PENDING;
        ComPtr<IUnknown> result;
        hr = op->GetActivateResult(&status, &result);
        if (SUCCEEDED(hr)) hr = status;
        if (SUCCEEDED(hr)) hr = result ? result.As(&client) : E_POINTER;
        SetEvent(ready.handle);
        return S_OK;
    }
};

static ComPtr<IAudioClient> activate(bool probe) {
    AUDIOCLIENT_ACTIVATION_PARAMS params{};
    params.ActivationType = AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK;
    params.ProcessLoopbackParams.TargetProcessId = GetCurrentProcessId();
    params.ProcessLoopbackParams.ProcessLoopbackMode = probe ?
        PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE : PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE;
    PROPVARIANT args{};
    args.vt = VT_BLOB;
    args.blob.cbSize = sizeof(params);
    args.blob.pBlobData = reinterpret_cast<BYTE*>(&params);
    auto callback = Make<Activated>();
    if (!callback) throw E_OUTOFMEMORY;
    ComPtr<IActivateAudioInterfaceAsyncOperation> asyncOp;
    check(ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
        __uuidof(IAudioClient), &args, callback.Get(), &asyncOp));
    if (WaitForSingleObject(callback->ready.handle, 8000) != WAIT_OBJECT_0)
        throw HRESULT_FROM_WIN32(ERROR_TIMEOUT);
    check(callback->hr);
    return callback->client;
}

static int capture(bool probe) {
    HANDLE output = GetStdHandle(STD_OUTPUT_HANDLE);
    if (!probe && GetFileType(output) != FILE_TYPE_PIPE) return 2;
    auto client = activate(probe);
    WAVEFORMATEX format{WAVE_FORMAT_PCM,2,48000,192000,4,16,0};
    const DWORD flags = AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK |
                        AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
    check(client->Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 0, 0, &format, nullptr));
    Event ready;
    check(client->SetEventHandle(ready.handle));
    ComPtr<IAudioCaptureClient> reader;
    check(client->GetService(IID_PPV_ARGS(&reader)));
    check(client->Start());
    if (probe) {
        // Only includes this nonrendering process. Do not read other apps.
        check(client->Stop());
        puts("Process loopback ready: stereo, 48000 Hz, PCM16. No audio rendered or retained.");
        return 0;
    }
    std::vector<BYTE> chunk;
    for (;;) {
        const DWORD state = WaitForSingleObject(ready.handle, 1000);
        if (state == WAIT_TIMEOUT) continue;
        if (state != WAIT_OBJECT_0) throw HRESULT_FROM_WIN32(GetLastError());
        for (;;) {
            UINT32 frames = 0;
            check(reader->GetNextPacketSize(&frames));
            if (!frames) break;
            BYTE* data = nullptr;
            DWORD status = 0;
            HRESULT hr = reader->GetBuffer(&data, &frames, &status, nullptr, nullptr);
            if (hr == AUDCLNT_S_BUFFER_EMPTY) break;
            check(hr);
            if (!frames || frames > 48000) throw E_UNEXPECTED;
            chunk.resize(size_t(frames) * 4);
            if (status & AUDCLNT_BUFFERFLAGS_SILENT) std::fill(chunk.begin(), chunk.end(), BYTE(0));
            else if (data) memcpy(chunk.data(),data,chunk.size());
            else throw E_POINTER;
            check(reader->ReleaseBuffer(frames));
            DWORD offset = 0;
            while (offset < chunk.size()) {
                DWORD sent = 0;
                if (!WriteFile(output,chunk.data()+offset,DWORD(chunk.size())-offset,&sent,nullptr) || !sent)
                    return 0;
                offset += sent;
            }
        }
    }
}

int wmain(int argc, wchar_t** argv) {
    if (argc != 2 || (wcscmp(argv[1],L"--probe") && wcscmp(argv[1],L"--pipe"))) return 2;
    int code = 1;
    try {
        check(CoInitializeEx(nullptr,COINIT_MULTITHREADED));
        code = capture(!wcscmp(argv[1],L"--probe"));
    } catch (HRESULT hr) {
        fwprintf(stderr,L"Windows application audio failed (0x%08lX).\n",hr);
    } catch (...) {
        fputs("Windows application audio failed.\n",stderr);
    }
    CoUninitialize();
    return code;
}
