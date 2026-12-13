// SPDX-License-Identifier: MIT
// All COM interfaces belong to the calling thread except the agile activation callback.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#define COBJMACROS
#define UNICODE
#include <windows.h>
#include <avrt.h>
#include <initguid.h>
#include <mmdeviceapi.h>
#include <audioclient.h>
#include <audioclientactivationparams.h>
#include <endpointvolume.h>
#include <audiopolicy.h>
#include <stdint.h>
#include <stdlib.h>
#include <math.h>

// Use the Windows SDK interface IDs explicitly. C has no __uuidof operator.
static const GUID devices_class = {0xbcde0395,0xe52f,0x467c,{0x8e,0x3d,0xc4,0x57,0x92,0x91,0x69,0x2e}};
static const GUID devices_iid = {0xa95664d2,0x9614,0x4f35,{0xa7,0x46,0xde,0x8d,0xb6,0x36,0x17,0xe6}};
static const GUID endpoint_iid = {0x5cdf2c82,0x841e,0x4546,{0x97,0x22,0x0c,0xf7,0x40,0x78,0x22,0x9a}};
static const GUID client_iid = {0x1cb9ad4c,0xdbfa,0x4c32,{0xb1,0x78,0xc2,0xf5,0x68,0xa7,0x03,0xb2}};
static const GUID capture_iid = {0xc8adbd64,0xe71e,0x48a0,{0xa4,0xde,0x18,0x5c,0x39,0x5c,0xd3,0x17}};
static const GUID render_iid = {0xf294acfc,0x3146,0x4483,{0xa7,0xbf,0xad,0xdc,0xa7,0xc2,0x60,0xe2}};
static const GUID slider_iid = {0x87ce5498,0x68d6,0x44e5,{0x92,0x15,0x6d,0xa4,0x7e,0xf8,0x83,0xd8}};
static const GUID session_iid = {0xf4b1a599,0x7266,0x4319,{0xa8,0xca,0xe7,0x0a,0xcb,0x11,0xe8,0xcd}};
static const GUID manager_iid = {0x77aa99a0,0x1bd6,0x484f,{0x8b,0xc7,0x2c,0x65,0x4c,0x9a,0x9b,0x6f}};
static const GUID meter_iid = {0xc02216f6,0x8c67,0x4b5b,{0x9d,0x00,0xd0,0x08,0xe7,0x3e,0x00,0x64}};
static const GUID callback_iid = {0x41d949ab,0x9862,0x444a,{0x80,0xf6,0xc2,0x61,0x33,0x4d,0xa5,0xeb}};
static const GUID agile_iid = {0x94ea2b94,0xe9cc,0x49e0,{0xc0,0xff,0xee,0x64,0xca,0x8f,0x5b,0x90}};

#define RELEASE(p) do { if (p) { (p)->lpVtbl->Release(p); (p)=NULL; } } while (0)
#define CHECK(expr) do { hr=(expr); if (FAILED(hr)) goto done; } while(0)
#define TRY(expr) do { HRESULT status_=(expr); if (FAILED(status_)) return status_; } while(0)
#define WINERR() HRESULT_FROM_WIN32(GetLastError())

// Scope the Audio task to this thread. Keep default scheduling if unavailable.
HANDLE oa_audio_priority(void) {
    DWORD index=0;
    return AvSetMmThreadCharacteristicsW(L"Audio",&index);
}
void oa_audio_revert(HANDLE task) {
    if (task) AvRevertMmThreadCharacteristics(task);
}
uint64_t oa_ticks(void) { return GetTickCount64(); }

typedef struct {
    IMMDeviceEnumerator *enumerator;
    IMMDevice *device;
    IAudioEndpointVolume *volume;
    LPWSTR id;
    float level;
    BOOL muted;
} Endpoint;

static HRESULT endpoint_open(Endpoint *e) {
    HRESULT hr;
    IPropertyStore *store=NULL;
    PROPVARIANT form={0};
    CHECK(CoCreateInstance(&devices_class,NULL,CLSCTX_INPROC_SERVER,&devices_iid,(void**)&e->enumerator));
    CHECK(IMMDeviceEnumerator_GetDefaultAudioEndpoint(e->enumerator,eRender,eMultimedia,&e->device));
    CHECK(IMMDevice_OpenPropertyStore(e->device,STGM_READ,&store));
    CHECK(IPropertyStore_GetValue(store,&PKEY_AudioEndpoint_FormFactor,&form));
    if (form.vt!=VT_UI4 || form.ulVal!=Speakers) { hr=HRESULT_FROM_WIN32(ERROR_BAD_DEVICE); goto done; }
    CHECK(IMMDevice_GetId(e->device,&e->id));
    CHECK(IMMDevice_Activate(e->device,&endpoint_iid,CLSCTX_ALL,NULL,(void**)&e->volume));
    CHECK(IAudioEndpointVolume_GetMute(e->volume,&e->muted));
    CHECK(IAudioEndpointVolume_GetMasterVolumeLevelScalar(e->volume,&e->level));
done:
    PropVariantClear(&form);
    RELEASE(store);
    return hr;
}
static void endpoint_close(Endpoint *e) {
    CoTaskMemFree(e->id);
    RELEASE(e->volume); RELEASE(e->device); RELEASE(e->enumerator);
}
static BOOL still_default(Endpoint *e) {
    LPWSTR id=NULL;
    IMMDevice *d=NULL;
    BOOL current=SUCCEEDED(IMMDeviceEnumerator_GetDefaultAudioEndpoint(e->enumerator,eRender,eMultimedia,&d))
        && SUCCEEDED(IMMDevice_GetId(d,&id)) && wcscmp(id,e->id)==0;
    CoTaskMemFree(id); RELEASE(d);
    return current;
}
static HRESULT ensure_mute(Endpoint *e) {
    BOOL muted=FALSE;
    TRY(IAudioEndpointVolume_GetMute(e->volume,&muted));
    if (!muted) {
        TRY(IAudioEndpointVolume_SetMute(e->volume,TRUE,NULL));
        TRY(IAudioEndpointVolume_GetMute(e->volume,&muted));
    }
    return muted ? S_OK : E_FAIL;
}
static HRESULT restore(Endpoint *e) {
    // Never release mute at a level inherited from a hearing aid slider.
    TRY(ensure_mute(e));
    TRY(IAudioEndpointVolume_SetMasterVolumeLevelScalar(e->volume,e->level,NULL));
    return IAudioEndpointVolume_SetMute(e->volume,e->muted,NULL);
}

// Windows can invoke or release this object after a timeout. Keep it alive
// through COM reference counting rather than pointing at a stack callback.
typedef struct {
    IActivateAudioInterfaceCompletionHandler iface;
    LONG refs;
    HANDLE event;
    HRESULT result;
    IAudioClient *client;
} Completion;
typedef IActivateAudioInterfaceCompletionHandler Handler;

static ULONG STDMETHODCALLTYPE add_ref(Handler *h) {
    return (ULONG)InterlockedIncrement(&((Completion*)h)->refs);
}
static ULONG STDMETHODCALLTYPE release(Handler *h) {
    Completion *c=(Completion*)h;
    ULONG refs=(ULONG)InterlockedDecrement(&c->refs);
    if (!refs) {
        RELEASE(c->client);
        CloseHandle(c->event);
        free(c);
    }
    return refs;
}
static HRESULT STDMETHODCALLTYPE query(Handler *h, REFIID id, void **out) {
    if (!out) return E_POINTER;
    *out=NULL;
    if (!IsEqualIID(id,&IID_IUnknown) && !IsEqualIID(id,&callback_iid) && !IsEqualIID(id,&agile_iid))
        return E_NOINTERFACE;
    add_ref(h); *out=h; return S_OK;
}
static HRESULT STDMETHODCALLTYPE completed(Handler *h, IActivateAudioInterfaceAsyncOperation *op) {
    Completion *c=(Completion*)h;
    IUnknown *obj=NULL;
    HRESULT result=E_PENDING;
    HRESULT hr=IActivateAudioInterfaceAsyncOperation_GetActivateResult(op,&result,&obj);
    if (SUCCEEDED(hr)) hr=result;
    if (SUCCEEDED(hr)) hr=obj?IUnknown_QueryInterface(obj,&client_iid,(void**)&c->client):E_POINTER;
    RELEASE(obj);
    c->result=hr;
    SetEvent(c->event);
    return S_OK;
}
static IActivateAudioInterfaceCompletionHandlerVtbl vtable={query,add_ref,release,completed};

static HRESULT activate(BOOL probe, IAudioClient **out) {
    HRESULT hr=E_FAIL;
    IActivateAudioInterfaceAsyncOperation *op=NULL;
    AUDIOCLIENT_ACTIVATION_PARAMS params={0};
    params.ActivationType=AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK;
    params.ProcessLoopbackParams.TargetProcessId=GetCurrentProcessId();
    params.ProcessLoopbackParams.ProcessLoopbackMode=probe?
        PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE:PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE;
    PROPVARIANT arg={0};
    arg.vt=VT_BLOB; arg.blob.cbSize=sizeof(params); arg.blob.pBlobData=(BYTE*)&params;
    Completion *c=(Completion*)calloc(1,sizeof(Completion));
    if (!c) return E_OUTOFMEMORY;
    c->iface.lpVtbl=&vtable;
    c->refs=1;
    c->event=CreateEventW(NULL,FALSE,FALSE,NULL);
    if (!c->event) { hr=WINERR(); free(c); return hr; }
    CHECK(ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,&client_iid,&arg,&c->iface,&op));
    if (WaitForSingleObject(c->event,8000)!=WAIT_OBJECT_0) { hr=HRESULT_FROM_WIN32(ERROR_TIMEOUT); goto done; }
    CHECK(c->result);
    *out=c->client; c->client=NULL;
done:
    RELEASE(op); release(&c->iface);
    return hr;
}

#define PCM_SAMPLES 1920u
typedef struct {
    Endpoint speaker;
    IAudioClient *client;
    IAudioCaptureClient *reader;
    HANDLE event;
    HANDLE timer;
    int16_t blocks[4][PCM_SAMPLES]; // three completed blocks, one partial
    unsigned head, count, used;
    uint32_t dropped, discontinuities;
} Host;
void oa_close(Host *s) {
    if (!s) return;
    if (s->client) IAudioClient_Stop(s->client);
    RELEASE(s->reader); RELEASE(s->client);
    if (s->event) CloseHandle(s->event);
    if (s->timer) CloseHandle(s->timer);
    endpoint_close(&s->speaker);
    SecureZeroMemory(s,sizeof(*s)); free(s);
    CoUninitialize();
}
HRESULT oa_open(Host **out, BOOL probe) {
    HRESULT hr;
    Host *s=(Host*)calloc(1,sizeof(Host));
    if (!s) return E_OUTOFMEMORY;
    hr=CoInitializeEx(NULL,COINIT_MULTITHREADED);
    if (FAILED(hr)) { free(s); return hr; }
    CHECK(endpoint_open(&s->speaker));
    CHECK(activate(probe,&s->client));
    WAVEFORMATEX format={WAVE_FORMAT_PCM,2,48000,192000,4,16,0};
    const DWORD flags=AUDCLNT_STREAMFLAGS_LOOPBACK|AUDCLNT_STREAMFLAGS_EVENTCALLBACK|
        AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM|AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
    CHECK(IAudioClient_Initialize(s->client,AUDCLNT_SHAREMODE_SHARED,flags,0,0,&format,NULL));
    s->event=CreateEventW(NULL,FALSE,FALSE,NULL);
    if (!s->event) { hr=WINERR(); goto done; }
    if (!probe) s->timer=CreateWaitableTimerExW(NULL,NULL,
        CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,TIMER_MODIFY_STATE|SYNCHRONIZE);
    CHECK(IAudioClient_SetEventHandle(s->client,s->event));
    CHECK(IAudioClient_GetService(s->client,&capture_iid,(void**)&s->reader));
    if (probe) CHECK(IAudioClient_Start(s->client));
    *out=s;
    return S_OK;
done:
    oa_close(s);
    return hr;
}
HRESULT oa_start(Host *s) {
    if (!still_default(&s->speaker)) return AUDCLNT_E_DEVICE_INVALIDATED;
    BOOL muted=FALSE;
    TRY(IAudioEndpointVolume_GetMute(s->speaker.volume,&muted));
    if (!muted) return E_ABORT;
    return IAudioClient_Start(s->client);
}
HRESULT oa_recover(Host *s) { return restore(&s->speaker); }

// Independent check on a delayed heartbeat. Never permit a changed endpoint,
// an unmute, or a failed query to be treated as a successful confirmation.
HRESULT oa_verify_mute(Host *s) {
    if (!still_default(&s->speaker)) return AUDCLNT_E_DEVICE_INVALIDATED;
    BOOL muted=FALSE;
    TRY(IAudioEndpointVolume_GetMute(s->speaker.volume,&muted));
    if (!muted) {
        TRY(ensure_mute(&s->speaker));
        return E_ABORT;
    }
    return still_default(&s->speaker) ? S_OK : AUDCLNT_E_DEVICE_INVALIDATED;
}

// Check an instantaneous mixer snapshot without collecting session names,
// application identifiers or process handles. Run only outside streaming.
static BOOL mixer_signal(Host *s, BOOL want_muted) {
    static const GUID session2_iid={0xbfb7ff88,0x7239,0x4fc9,{0x8f,0xa2,0x07,0xc9,0x50,0xbe,0x9c,0x6d}};
    IAudioSessionManager2 *manager=NULL;
    IAudioSessionEnumerator *list=NULL;
    int count=0;
    BOOL found=FALSE;
    if (FAILED(IMMDevice_Activate(s->speaker.device,&manager_iid,CLSCTX_ALL,NULL,(void**)&manager)) ||
        FAILED(IAudioSessionManager2_GetSessionEnumerator(manager,&list)) ||
        FAILED(IAudioSessionEnumerator_GetCount(list,&count))) goto done;
    for (int i=0;i<count && !found;i++) {
        IAudioSessionControl *session=NULL;
        IAudioSessionControl2 *source=NULL;
        ISimpleAudioVolume *volume=NULL;
        IAudioMeterInformation *meter=NULL;
        AudioSessionState state=AudioSessionStateInactive;
        BOOL muted=FALSE;
        float peak=0;
        found=SUCCEEDED(IAudioSessionEnumerator_GetSession(list,i,&session)) &&
            SUCCEEDED(IAudioSessionControl_GetState(session,&state)) && state==AudioSessionStateActive &&
            SUCCEEDED(IAudioSessionControl_QueryInterface(session,&slider_iid,(void**)&volume)) &&
            SUCCEEDED(ISimpleAudioVolume_GetMute(volume,&muted)) && muted==want_muted &&
            (want_muted || (SUCCEEDED(IAudioSessionControl_QueryInterface(session,&session2_iid,(void**)&source)) &&
                IAudioSessionControl2_IsSystemSoundsSession(source)==S_FALSE)) &&
            SUCCEEDED(IAudioSessionControl_QueryInterface(session,&meter_iid,(void**)&meter)) &&
            SUCCEEDED(IAudioMeterInformation_GetPeakValue(meter,&peak)) && peak>0.0001f;
        RELEASE(meter); RELEASE(source); RELEASE(volume); RELEASE(session);
    }
done:
    RELEASE(list); RELEASE(manager);
    return found;
}

BOOL oa_muted_player(Host *s) { return mixer_signal(s,TRUE); }
BOOL oa_app_audio(Host *s) { return mixer_signal(s,FALSE); }

static void enqueue(Host *s, const int16_t *data, unsigned samples) {
    while (samples) {
        unsigned n=samples<PCM_SAMPLES-s->used?samples:PCM_SAMPLES-s->used;
        int16_t *dst=s->blocks[(s->head+s->count)%4]+s->used;
        if (data) { memcpy(dst,data,n*sizeof(*data)); data+=n; }
        else memset(dst,0,n*sizeof(*dst));
        s->used+=n;
        samples-=n;
        if (s->used==PCM_SAMPLES) {
            s->used=0;
            if (s->count==3) { s->head=(s->head+1)%4; ++s->dropped; }
            else ++s->count;
        }
    }
}
// Drain on each capture event, even if the next ASHA packet is not yet due.
// Process-loopback often returns 10 ms packets, half an ASHA frame.
HRESULT oa_drain(Host *s, BOOL due) {
    if (!due && WaitForSingleObject(s->event,0)==WAIT_TIMEOUT) return S_OK;
    for (unsigned i=0;i<128;i++) {
        UINT32 n=0;
        TRY(IAudioCaptureClient_GetNextPacketSize(s->reader,&n));
        if (!n) break;
        BYTE *data=NULL;
        DWORD flags=0;
        HRESULT hr=IAudioCaptureClient_GetBuffer(s->reader,&data,&n,&flags,NULL,NULL);
        if (hr==AUDCLNT_S_BUFFER_EMPTY) break;
        if (FAILED(hr)) return hr;
        BOOL silent=(flags&AUDCLNT_BUFFERFLAGS_SILENT)!=0;
        if (!n || n>48000 || (!silent && !data)) {
            IAudioCaptureClient_ReleaseBuffer(s->reader,n);
            return E_UNEXPECTED;
        }
        // A discontinuity describes a gap before this packet. Keep already
        // captured samples and the current packet, as in the original listener.
        if (flags&AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY) ++s->discontinuities;
        enqueue(s,silent?NULL:(const int16_t*)data,n*2);
        TRY(IAudioCaptureClient_ReleaseBuffer(s->reader,n));
    }
    return S_OK;
}
HRESULT oa_read(Host *s, int16_t *block, uint32_t *dropped, uint32_t *gaps) {
    *dropped=s->dropped;
    *gaps=s->discontinuities;
    s->dropped=s->discontinuities=0;
    if (!s->count) return S_FALSE;
    memcpy(block,s->blocks[s->head],PCM_SAMPLES*sizeof(*block));
    s->head=(s->head+1)%4; --s->count;
    return S_OK;
}

BOOL oa_precise(Host *s) { return s->timer!=NULL; }
// Wake for capture or the next packet/pump deadline. Drain any auto-reset
// capture event we consume before returning to the Bluetooth worker.
HRESULT oa_wait_audio(Host *s, unsigned micros) {
    if (!micros) return S_OK;
    if (micros>4000) micros=4000;
    LARGE_INTEGER delay;
    delay.QuadPart=-10LL*micros;
    if (s->timer && !SetWaitableTimer(s->timer,&delay,0,NULL,NULL,FALSE)) {
        CloseHandle(s->timer);
        s->timer=NULL;
    }
    HANDLE handles[2]={s->event,s->timer};
    DWORD rc=WaitForMultipleObjects(s->timer?2:1,handles,FALSE,
        s->timer?20:(micros+999)/1000);
    if (rc==WAIT_FAILED) return WINERR();
    return rc==WAIT_OBJECT_0 ? oa_drain(s,TRUE) : S_OK;
}

// This process has no authority over the radio. Only its own silent mixer
// session, the verified speaker endpoint and registered media buttons are used.
typedef struct {
    IAudioClient *client;
    IAudioRenderClient *renderer;
    ISimpleAudioVolume *slider;
    UINT32 capacity;
    BOOL keys[3];
    unsigned previous;
} Mixer;

static HRESULT pump_silence(Mixer *m) {
    UINT32 queued=0;
    BYTE *unused;
    TRY(IAudioClient_GetCurrentPadding(m->client,&queued));
    if (queued>=m->capacity) return S_OK;
    UINT32 n=m->capacity-queued;
    TRY(IAudioRenderClient_GetBuffer(m->renderer,n,&unused));
    return IAudioRenderClient_ReleaseBuffer(m->renderer,n,AUDCLNT_BUFFERFLAGS_SILENT);
}
static HRESULT mixer_open(Mixer *m, IMMDevice *device, BYTE initial) {
    HRESULT hr;
    WAVEFORMATEX *format=NULL;
    IAudioSessionControl *session=NULL;
    CHECK(IMMDevice_Activate(device,&client_iid,CLSCTX_INPROC_SERVER,NULL,(void**)&m->client));
    CHECK(IAudioClient_GetMixFormat(m->client,&format));
    CHECK(IAudioClient_Initialize(m->client,AUDCLNT_SHAREMODE_SHARED,AUDCLNT_STREAMFLAGS_NOPERSIST,
        5000000,0,format,NULL));
    CHECK(IAudioClient_GetService(m->client,&render_iid,(void**)&m->renderer));
    CHECK(IAudioClient_GetService(m->client,&slider_iid,(void**)&m->slider));
    CHECK(IAudioClient_GetService(m->client,&session_iid,(void**)&session));
    CHECK(IAudioSessionControl_SetDisplayName(session,L"OpenASHA",NULL));
    CHECK(ISimpleAudioVolume_SetMasterVolume(m->slider,initial/100.0f,NULL));
    CHECK(ISimpleAudioVolume_SetMute(m->slider,FALSE,NULL));
    CHECK(IAudioClient_GetBufferSize(m->client,&m->capacity));
    CHECK(pump_silence(m));
    CHECK(IAudioClient_Start(m->client));
    for (int i=0;i<3;i++) m->keys[i]=RegisterHotKey(NULL,101+i,i?0:MOD_NOREPEAT,VK_VOLUME_MUTE+i);
    m->previous=initial?initial:30;
done:
    RELEASE(session);
    CoTaskMemFree(format);
    return hr;
}
static void mixer_close(Mixer *m) {
    for (int i=0;i<3;i++) if (m->keys[i]) UnregisterHotKey(NULL,101+i);
    if (m->client) IAudioClient_Stop(m->client);
    RELEASE(m->renderer); RELEASE(m->slider); RELEASE(m->client);
}
static HRESULT set_slider(Mixer *m, unsigned level) {
    TRY(ISimpleAudioVolume_SetMasterVolume(m->slider,(float)level/100.0f,NULL));
    return ISimpleAudioVolume_SetMute(m->slider,FALSE,NULL);
}
static HRESULT read_slider(Mixer *m, unsigned *level) {
    BOOL muted=FALSE;
    float value=0;
    TRY(ISimpleAudioVolume_GetMute(m->slider,&muted));
    TRY(ISimpleAudioVolume_GetMasterVolume(m->slider,&value));
    *level=muted?0:(unsigned)lroundf(value*100);
    return *level<=100 ? S_OK : E_UNEXPECTED;
}
static HRESULT buttons(Mixer *m) {
    MSG msg;
    while (PeekMessageW(&msg,NULL,WM_HOTKEY,WM_HOTKEY,PM_REMOVE)) {
        unsigned level;
        TRY(read_slider(m,&level));
        if (msg.wParam==101) {
            if (level) { m->previous=level; level=0; }
            else level=m->previous;
        } else if (msg.wParam==102) level=level>=2?level-2:0;
        else if (msg.wParam==103 && level<100) level+=level<70?2:1;
        TRY(set_slider(m,level));
    }
    return S_OK;
}
// Identifies a single endpoint for this anonymous pipe's lifetime. This is
// just a race check, never an authentication token or persistent identifier.
static uint64_t endpoint_tag(Endpoint *speaker) {
    uint64_t value=14695981039346656037ull;
    for (const WCHAR *p=speaker->id; *p; ++p) value=(value^*p)*1099511628211ull;
    return value;
}
uint64_t oa_tag(Host *s) { return endpoint_tag(&s->speaker); }

// OAG2 fixed records: kind/value, then the verification time on a shared clock.
static BOOL signal_record(HANDLE output, BYTE value) {
    BYTE record[9];
    uint64_t tick=GetTickCount64();
    record[0]=value;
    memcpy(record+1,&tick,sizeof(tick));
    DWORD written=0;
    return WriteFile(output,record,sizeof(record),&written,NULL) && written==sizeof(record);
}
static HRESULT guard_run(Endpoint *speaker, Mixer *m, HANDLE input, HANDLE output, BYTE initial) {
    HRESULT hr;
    BOOL owned=FALSE;
    BOOL ready=FALSE;
    float last=speaker->level;
    unsigned shown=initial, mirrored=initial;
    ULONGLONG next_check=0;
    CHECK(mixer_open(m,speaker->device,initial));
    if (!still_default(speaker)) { hr=AUDCLNT_E_DEVICE_INVALIDATED; goto done; }
    owned=TRUE;
    CHECK(ensure_mute(speaker));
    CHECK(IAudioEndpointVolume_SetMasterVolumeLevelScalar(speaker->volume,initial/100.0f,NULL));
    CHECK(ensure_mute(speaker));
    CHECK(IAudioEndpointVolume_GetMasterVolumeLevelScalar(speaker->volume,&last));
    ready=signal_record(output,0xfe);
    while (ready) {
        DWORD available=0;
        if (!PeekNamedPipe(input,NULL,0,NULL,&available,NULL)) break;
        if (available) {
            BYTE requests[128]; DWORD n=0;
            if (!ReadFile(input,requests,sizeof(requests),&n,NULL) || !n) break;
            if (requests[n-1]>100) break;
            CHECK(set_slider(m,requests[n-1]));
            shown=requests[n-1];
        }
        CHECK(pump_silence(m));
        CHECK(buttons(m));
        CHECK(ensure_mute(speaker));
        float current;
        CHECK(IAudioEndpointVolume_GetMasterVolumeLevelScalar(speaker->volume,&current));
        unsigned level;
        CHECK(read_slider(m,&level));
        if (fabsf(current-last)>=0.005f) {
            // A hardware control bypassed WM_HOTKEY or the master slider moved.
            last=current;
            level=(unsigned)lroundf(last*100);
            if (level>100) { hr=E_UNEXPECTED; goto done; }
            CHECK(set_slider(m,level));
        } else if (level!=mirrored) {
            CHECK(IAudioEndpointVolume_SetMasterVolumeLevelScalar(speaker->volume,level/100.f,NULL));
            CHECK(ensure_mute(speaker));
            CHECK(IAudioEndpointVolume_GetMasterVolumeLevelScalar(speaker->volume,&last));
        }
        mirrored=level;
        if (level!=shown) {
            if (!signal_record(output,(BYTE)level)) break;
            shown=level;
        }
        if (GetTickCount64()>=next_check) {
            if (!still_default(speaker)) { hr=AUDCLNT_E_DEVICE_INVALIDATED; goto done; }
            // Confirm after handling hardware-level changes. The streaming
            // worker need not make a blocking endpoint query per packet.
            CHECK(ensure_mute(speaker));
            if (!signal_record(output,0xfd)) break;
            next_check=GetTickCount64()+150;
        }
        MsgWaitForMultipleObjectsEx(0,NULL,10,QS_HOTKEY,MWMO_INPUTAVAILABLE);
    }
done:
    if (owned && FAILED(restore(speaker))) return E_ABORT;
    return hr;
}
int oa_guard(void) {
    HANDLE input=GetStdHandle(STD_INPUT_HANDLE),output=GetStdHandle(STD_OUTPUT_HANDLE);
    if (GetFileType(input)!=FILE_TYPE_PIPE || GetFileType(output)!=FILE_TYPE_PIPE) return 2;
    BYTE header[13]; DWORD n=0;
    if (!ReadFile(input,header,sizeof(header),&n,NULL) || n!=sizeof(header)
        || memcmp(header,"OAG2",4)!=0 || header[4]>30) return 2;
    uint64_t requested=0;
    memcpy(&requested,header+5,sizeof(requested));
    if (FAILED(CoInitializeEx(NULL,COINIT_MULTITHREADED))) return 3;
    Endpoint speaker={0}; Mixer mixer={0};
    HRESULT hr=endpoint_open(&speaker);
    if (SUCCEEDED(hr)) {
        if (endpoint_tag(&speaker)!=requested) hr=AUDCLNT_E_DEVICE_INVALIDATED;
        else {
            HANDLE task=oa_audio_priority();
            hr=guard_run(&speaker,&mixer,input,output,header[4]);
            oa_audio_revert(task);
        }
    }
    mixer_close(&mixer);
    endpoint_close(&speaker);
    CoUninitialize();
    if (hr==E_ABORT) return 6;
    return FAILED(hr)?5:0;
}
int oa_pending(HANDLE pipe) {
    DWORD n=0;
    return PeekNamedPipe(pipe,NULL,0,NULL,&n,NULL)?(int)n:-1;
}
