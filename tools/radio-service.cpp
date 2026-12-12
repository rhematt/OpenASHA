// SPDX-License-Identifier: MIT
// Demand-start, fixed-function broker. No IPC payloads, external paths or child processes.
#define OPENASHA_SERVICE
#include "exclusive-radio.cpp"

static wchar_t name[] = L"OpenASHA.Radio";
static SERVICE_STATUS_HANDLE registration;
static HANDLE stopped, pulse;

static void report(DWORD state,DWORD code=0) {
    SERVICE_STATUS s{};
    s.dwServiceType=SERVICE_WIN32_OWN_PROCESS;
    s.dwCurrentState=state;
    s.dwControlsAccepted=state==SERVICE_RUNNING ? SERVICE_ACCEPT_STOP|SERVICE_ACCEPT_SHUTDOWN : 0;
    s.dwWin32ExitCode=code;
    if (state==SERVICE_START_PENDING || state==SERVICE_STOP_PENDING) {
        s.dwWaitHint=45000;
        s.dwCheckPoint=1;
    }
    SetServiceStatus(registration,&s);
}

static DWORD WINAPI control(DWORD action,DWORD,LPVOID,LPVOID) {
    if (action==SERVICE_CONTROL_STOP || action==SERVICE_CONTROL_SHUTDOWN) SetEvent(stopped);
    else if (action==128) SetEvent(pulse);
    else if (action!=SERVICE_CONTROL_INTERROGATE) return ERROR_CALL_NOT_IMPLEMENTED;
    return NO_ERROR;
}

static void WINAPI serve(DWORD,LPWSTR*) {
    registration=RegisterServiceCtrlHandlerExW(name,control,nullptr);
    if (!registration) return;
    report(SERVICE_START_PENDING);
    stopped=CreateEventW(nullptr,TRUE,FALSE,nullptr);
    pulse=CreateEventW(nullptr,FALSE,FALSE,nullptr);
    bool restore=false;
    DWORD code=ERROR_INVALID_STATE;
    try {
        // Verify the exact existing OEM device and both staged INF nodes before changing it.
        if (stopped && pulse && !deviceAction(L"original") &&
            !deviceAction(L"check-oem") && !deviceAction(L"check-winusb")) {
            restore=true;
            if (!deviceAction(L"switch") && waitFor(L"exclusive")) {
                report(SERVICE_RUNNING);
                HANDLE events[]={stopped,pulse};
                // Missing heartbeat (including a crashed UI/worker) releases the radio.
                DWORD result;
                do { result=WaitForMultipleObjects(2,events,FALSE,15000); }
                while (result==WAIT_OBJECT_0+1);
                code=result==WAIT_OBJECT_0 ? NO_ERROR : ERROR_TIMEOUT;
            } else if (lastFailure) code=lastFailure;
        }
    } catch (...) { code=ERROR_GEN_FAILURE; }
    report(SERVICE_STOP_PENDING);
    if (restore) {
        try {
            if (deviceAction(L"restore") || !waitFor(L"original")) code=ERROR_DEVICE_NOT_AVAILABLE;
        } catch (...) { code=ERROR_GEN_FAILURE; }
    }
    // The process owns this single service. Event handles close on process exit.
    report(SERVICE_STOPPED,code);
}

int wmain(int argc,wchar_t** argv) {
    SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
    if (argc==2 && !wcscmp(argv[1],L"detect")) return detect();
    if (!loadBinding()) return ERROR_INVALID_DATA;
    if (argc==2 && !wcscmp(argv[1],L"original")) return deviceAction(L"original");
    if (argc!=1) return ERROR_INVALID_PARAMETER;
    SERVICE_TABLE_ENTRYW services[]={{name,serve},{nullptr,nullptr}};
    return StartServiceCtrlDispatcherW(services) ? 0 : 1;
}
