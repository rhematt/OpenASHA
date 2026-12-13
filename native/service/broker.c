// SPDX-License-Identifier: MIT
// Only a fixed restore-only verb is accepted in addition to normal lease starts.
#include "internal.h"

static WCHAR name[] = OA_SERVICE;
static SERVICE_STATUS_HANDLE registration;
static HANDLE stop_event, pulse_event;

static void report(DWORD state, DWORD rc) {
    SERVICE_STATUS status = {0};
    status.dwServiceType = SERVICE_WIN32_OWN_PROCESS;
    status.dwCurrentState = state;
    status.dwWin32ExitCode = rc;
    if (state == SERVICE_RUNNING) status.dwControlsAccepted = SERVICE_ACCEPT_STOP|SERVICE_ACCEPT_PRESHUTDOWN;
    if (state == SERVICE_START_PENDING || state == SERVICE_STOP_PENDING) {
        status.dwWaitHint = 45000;
        status.dwCheckPoint = 1;
    }
    SetServiceStatus(registration, &status);
}

static DWORD WINAPI control(DWORD code, DWORD event, LPVOID data, LPVOID context) {
    (void)event; (void)data; (void)context;
    if (code == SERVICE_CONTROL_STOP || code == SERVICE_CONTROL_PRESHUTDOWN ||
        code == SERVICE_CONTROL_SHUTDOWN) SetEvent(stop_event);
    else if (code == OA_CONTROL_PULSE) SetEvent(pulse_event);
    else if (code != SERVICE_CONTROL_INTERROGATE) return ERROR_CALL_NOT_IMPLEMENTED;
    return NO_ERROR;
}

static void WINAPI serve(DWORD argc, LPWSTR *argv) {
    registration = RegisterServiceCtrlHandlerExW(name, control, NULL);
    if (!registration) return;
    report(SERVICE_START_PENDING, 0);
    // The SCM supplies the service name first. Recovery never enters the
    // lease path, even if Windows has rebound the radio since the request.
    if (argc && (!argv || !argv[0] || _wcsicmp(argv[0], name))) {
        report(SERVICE_STOPPED, ERROR_INVALID_PARAMETER);
        return;
    }
    if (argc > 1) {
        DWORD code = ERROR_INVALID_PARAMETER;
        if (argc == 2 && argv && argv[1] && !wcscmp(argv[1], OA_RESTORE_ONLY)) {
            Binding saved;
            code = read_binding(&saved);
            if (!code && device_action(&saved, CheckWindows)) {
                code = device_action(&saved, RecoverOwned);
                if (!code) code = wait_online(&saved, CheckWindows);
            }
        }
        report(SERVICE_STOPPED, code);
        return;
    }
    stop_event = CreateEventW(NULL, TRUE, FALSE, NULL);
    pulse_event = CreateEventW(NULL, FALSE, FALSE, NULL);
    Binding binding;
    DWORD rc = stop_event && pulse_event ? read_binding(&binding) : ERROR_NOT_ENOUGH_MEMORY;
    if (!rc) rc = device_action(&binding, CheckWindows);
    if (!rc) rc = device_action(&binding, CheckOEM);
    if (!rc) rc = device_action(&binding, CheckWinUSB);
    // The recovery obligation begins before the first device modification.
    bool restore = !rc;
    if (!rc) rc = device_action(&binding, TakeRadio);
    if (!rc) rc = wait_online(&binding, CheckExclusive);
    if (!rc) {
        HANDLE events[] = {stop_event, pulse_event};
        report(SERVICE_RUNNING, 0);
        DWORD result;
        do { result = WaitForMultipleObjects(2, events, FALSE, 15000); }
        while (result == WAIT_OBJECT_0+1);
        rc = result == WAIT_OBJECT_0 ? ERROR_SUCCESS : ERROR_TIMEOUT;
    }
    report(SERVICE_STOP_PENDING, 0);
    if (restore) {
        DWORD recovery = device_action(&binding, RestoreRadio);
        if (!recovery) recovery = wait_online(&binding, CheckWindows);
        if (recovery) rc = recovery;
    }
    // The process is dedicated to this service. Leave the control events open
    // through the final status notification in case a handler is still running.
    report(SERVICE_STOPPED, rc);
}

DWORD broker_dispatch(void) {
    SERVICE_TABLE_ENTRYW entries[] = {{name, serve}, {NULL, NULL}};
    return StartServiceCtrlDispatcherW(entries) ? NO_ERROR : failure();
}

int wmain(int argc, WCHAR **argv) {
    if (!SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)) return (int)failure();
    return (int)(argc == 1 ? broker_dispatch() : administer(argc, argv));
}
