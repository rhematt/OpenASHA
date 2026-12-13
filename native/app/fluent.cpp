// SPDX-License-Identifier: MIT
// WebView2 is a local renderer. The Rust model alone handles actions.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <wincrypt.h>
#include <shlobj.h>
#include <wrl.h>
#include <WebView2.h>
#include <string>
#include <cwchar>
#include "commands.h"
using Microsoft::WRL::Callback;
using Microsoft::WRL::ComPtr;
extern "C" int oa_accelerator(UINT,int);

namespace {
constexpr UINT dispatch = WM_APP + 7;
struct Surface {
    HWND hwnd{};
    ComPtr<ICoreWebView2Controller> controller;
    ComPtr<ICoreWebView2> view;
    bool ready{}, started{}, failed{}, navigated{};
    void resize() {
        RECT r{};
        if (controller && GetClientRect(hwnd,&r)) {
            controller->put_Bounds(r);
            controller->put_IsVisible(IsWindowVisible(hwnd) && !IsIconic(hwnd));
        }
    }
};
Surface mainView, flyout;
ComPtr<ICoreWebView2Environment> environment;
std::wstring document, documentUri, latest, pendingName;
// NavigateToString reports the encoded document during navigation on some
// runtimes and about:blank on others. Never allow arbitrary data: documents.
bool localDocument(const wchar_t* uri) {
    return uri && (!wcscmp(uri,L"about:blank") || documentUri==uri);
}
bool closing{};
void publish(Surface& ui) {
    if (!ui.ready || latest.empty() || closing) return;
    const std::wstring data = std::wstring(ui.hwnd==flyout.hwnd?L"{\"quick\":true,\"model\":" : L"{\"quick\":false,\"model\":") + latest + L"}";
    ui.view->PostWebMessageAsJson(data.c_str());
}
void receive(Surface& ui, const wchar_t* body) {
    if (!body || closing || wcslen(body)>112) return;
    if (!wcscmp(body,L"ready")) { ui.ready=true; publish(ui); return; }
    if (!ui.ready || !IsWindowVisible(ui.hwnd) || !IsWindowEnabled(mainView.hwnd)) return;
    wchar_t* end=nullptr;
    long id=wcstol(body,&end,10);
    if (!end || *end!=L'|' || id<2 || id>19999) return;
    const wchar_t* number=end+1;
    long value=wcstol(number,&end,10);
    if (!end || end==number || *end!=L'|' || value<0 || value>1023) return;
    if (id!=2 && id!=3 && !(id>=10 && id<=25) && !(id>=30 && id<=57) && id<100) return;
    if (id==23) {
        if (wcslen(end+1)>40) return;
        pendingName.assign(end+1);
    } else if (end[1]) return;
    if (id==15 && value>100) return;
    if (&ui==&flyout) {
        if (id==3) {ShowWindow(ui.hwnd,SW_HIDE); return;}
        if (!(id==2||id==12||id==13||id==14||id==15||id==16||id==20||id==49)) return;
        if (id==12||id==20||id==2) ShowWindow(ui.hwnd,SW_HIDE);
    }
    PostMessage(mainView.hwnd,dispatch,id,value);
}
void makeView(Surface& surface) {
    if (surface.started || closing || !environment) return;
    surface.started=true;
    auto done=Callback<ICoreWebView2CreateCoreWebView2ControllerCompletedHandler>(
        [s=&surface](HRESULT result, ICoreWebView2Controller* ctrl)->HRESULT {
            if (closing) return S_OK;
            s->failed=true;
            if (FAILED(result)||!ctrl) return S_OK;
            s->controller=ctrl;
            if (FAILED(ctrl->get_CoreWebView2(&s->view))) return S_OK;
            auto* view=s->view.Get();
            ComPtr<ICoreWebView2Settings> settings;
            if (FAILED(view->get_Settings(&settings))) return S_OK;
            settings->put_AreDevToolsEnabled(FALSE);
            settings->put_AreDefaultContextMenusEnabled(FALSE);
            settings->put_AreHostObjectsAllowed(FALSE);
            settings->put_AreDefaultScriptDialogsEnabled(FALSE);
            settings->put_IsStatusBarEnabled(FALSE);
            settings->put_IsZoomControlEnabled(FALSE);
            EventRegistrationToken token{};
            if (s==&mainView && FAILED(ctrl->add_AcceleratorKeyPressed(
                Callback<ICoreWebView2AcceleratorKeyPressedEventHandler>(
                [](ICoreWebView2Controller*, ICoreWebView2AcceleratorKeyPressedEventArgs* args)->HRESULT {
                    COREWEBVIEW2_KEY_EVENT_KIND kind;
                    COREWEBVIEW2_PHYSICAL_KEY_STATUS physical{};
                    UINT key=0;
                    if (SUCCEEDED(args->get_KeyEventKind(&kind)) && kind==COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                        && SUCCEEDED(args->get_VirtualKey(&key)) && SUCCEEDED(args->get_PhysicalKeyStatus(&physical))
                        && oa_accelerator(key,physical.WasKeyDown)) args->put_Handled(TRUE);
                    return S_OK;
                }).Get(),&token))) return S_OK;
            if (FAILED(view->add_NavigationStarting(Callback<ICoreWebView2NavigationStartingEventHandler>(
                [s](ICoreWebView2*,ICoreWebView2NavigationStartingEventArgs* args)->HRESULT {
                    LPWSTR uri=nullptr;
                    bool ok=!s->navigated && SUCCEEDED(args->get_Uri(&uri)) && localDocument(uri);
                    if (ok) s->navigated=true;
                    CoTaskMemFree(uri);
                    return args->put_Cancel(!ok);
                }).Get(),&token))) return S_OK;
            view->add_NewWindowRequested(Callback<ICoreWebView2NewWindowRequestedEventHandler>(
                [](ICoreWebView2*, ICoreWebView2NewWindowRequestedEventArgs* e)->HRESULT {
                    return e->put_Handled(TRUE);
                }).Get(),&token);
            view->add_PermissionRequested(Callback<ICoreWebView2PermissionRequestedEventHandler>(
                [](ICoreWebView2*,ICoreWebView2PermissionRequestedEventArgs* e)->HRESULT {
                    return e->put_State(COREWEBVIEW2_PERMISSION_STATE_DENY);
                }).Get(),&token);
            if (FAILED(view->add_WebMessageReceived(Callback<ICoreWebView2WebMessageReceivedEventHandler>(
                [s](ICoreWebView2*,ICoreWebView2WebMessageReceivedEventArgs* args)->HRESULT {
                    LPWSTR source=nullptr, body=nullptr;
                    if (s->navigated && SUCCEEDED(args->get_Source(&source)) && localDocument(source)
                        && SUCCEEDED(args->TryGetWebMessageAsString(&body))) receive(*s,body);
                    CoTaskMemFree(body); CoTaskMemFree(source);
                    return S_OK;
                }).Get(),&token))) return S_OK;
            view->add_ProcessFailed(Callback<ICoreWebView2ProcessFailedEventHandler>(
                [s](ICoreWebView2*, ICoreWebView2ProcessFailedEventArgs* e)->HRESULT{
                    COREWEBVIEW2_PROCESS_FAILED_KIND kind;
                    if (!closing && SUCCEEDED(e->get_ProcessFailedKind(&kind)) &&
                        (kind==COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED ||
                         kind==COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED)) {
                        s->failed=true;
                        if (s->ready) PostMessage(mainView.hwnd,dispatch,CMD_EXIT,0);
                    }
                    return S_OK;
                }).Get(),&token);
            s->resize();
            s->failed=FAILED(view->NavigateToString(document.c_str()));
            return S_OK;
        });
    if (FAILED(environment->CreateCoreWebView2Controller(surface.hwnd,done.Get()))) surface.failed=true;
}
}
extern "C" int oa_web_start(HWND host, HWND quick, const char* html, int bytes) {
    mainView.hwnd=host; flyout.hwnd=quick;
    if (bytes<=0 || bytes>2000000) return 0;
    document.resize(bytes);
    auto n=MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,html,bytes,document.data(),bytes);
    if (!n) return 0;
    document.resize(n);
    DWORD length=0;
    const auto* data=reinterpret_cast<const BYTE*>(html);
    const DWORD format=CRYPT_STRING_BASE64|CRYPT_STRING_NOCRLF;
    if (!CryptBinaryToStringW(data,bytes,format,nullptr,&length) || !length) return 0;
    std::wstring encoded(length,L'\0');
    if (!CryptBinaryToStringW(data,bytes,format,encoded.data(),&length)) return 0;
    documentUri=L"data:text/html;charset=utf-8;base64,";
    documentUri.append(encoded.c_str());
    PWSTR local=nullptr;
    if (FAILED(SHGetKnownFolderPath(FOLDERID_LocalAppData,0,nullptr,&local))) return 0;
    std::wstring path=std::wstring(local)+L"\\OpenASHA\\WebView2";
    CoTaskMemFree(local);
    auto init=Callback<ICoreWebView2CreateCoreWebView2EnvironmentCompletedHandler>(
        [](HRESULT hr, ICoreWebView2Environment* env)->HRESULT{
            if (closing) return S_OK;
            if (FAILED(hr)||!env) mainView.failed=true;
            else {environment=env; makeView(mainView);}
            return S_OK;
        });
    if (FAILED(CreateCoreWebView2EnvironmentWithOptions(nullptr,path.c_str(),nullptr,init.Get()))) return 0;
    // Do not auto-connect until the bundled interface can receive Stop.
    const ULONGLONG end=GetTickCount64()+20000;
    while (!mainView.ready && !mainView.failed && GetTickCount64()<end) {
        MsgWaitForMultipleObjects(0,nullptr,FALSE,50,QS_ALLINPUT);
        MSG msg;
        while (PeekMessage(&msg,nullptr,0,0,PM_REMOVE)) {
            if (msg.message==WM_QUIT || (msg.message==dispatch && (msg.wParam==2||msg.wParam==5))) return 0;
            TranslateMessage(&msg); DispatchMessage(&msg);
        }
    }
    return mainView.ready;
}
extern "C" void oa_web_resize(HWND hwnd) {
    Surface& s=hwnd==flyout.hwnd?flyout:mainView;
    if (hwnd==s.hwnd) s.resize();
}
extern "C" void oa_web_focus(HWND hwnd) {
    Surface& s=hwnd==flyout.hwnd?flyout:mainView;
    if (&s==&flyout) makeView(s);
    s.resize();
    if (s.controller) s.controller->MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
    publish(s);
}
extern "C" void oa_web_action(int command) {
    if (!mainView.ready) return;
    if (command==CMD_PASTE) {
        // Only the native Edit menu requests this, while editing a pair name.
        // Keyboard Paste stays in WebView2. The page has no clipboard permission.
        if (!OpenClipboard(mainView.hwnd)) return;
        HANDLE h=GetClipboardData(CF_UNICODETEXT);
        std::wstring text;
        if (h) {
            const auto* chars=static_cast<const wchar_t*>(GlobalLock(h));
            if (chars) {
                const size_t cap=GlobalSize(h)/sizeof(wchar_t);
                text.assign(chars,wcsnlen_s(chars,cap<40?cap:40));
                if (!text.empty() && IS_HIGH_SURROGATE(text.back())) text.pop_back();
                GlobalUnlock(h);
            }
        }
        CloseClipboard();
        if (!text.empty()) mainView.view->PostWebMessageAsString(text.c_str());
        return;
    }
    mainView.view->PostWebMessageAsJson((L"{\"key\":"+std::to_wstring(command)+L"}").c_str());
}
extern "C" void oa_web_state(const wchar_t* json) {
    latest=json;
    if (IsWindowVisible(mainView.hwnd)) publish(mainView);
    if (IsWindowVisible(flyout.hwnd)) publish(flyout);
}
extern "C" void oa_name(int, wchar_t* out) {
    wcscpy_s(out,41,pendingName.c_str());
    pendingName.clear();
}
extern "C" void oa_web_stop() {
    closing=true;
    for (auto s:{&flyout,&mainView}) {
        if (s->controller) s->controller->Close();
        s->view.Reset();s->controller.Reset();
    }
    environment.Reset();
}
