// SPDX-License-Identifier: MIT
// The only interface to the fixed-function service is the Windows SCM.
// Keep the handle and PID of our own process generation to avoid signalling
// a replacement session after the watchdog released the original lease.
#include "internal.h"
#include "radio.h"
#include <shellapi.h>
#include <sddl.h>

static SRWLOCK gate = SRWLOCK_INIT;
static SC_HANDLE lease;
static DWORD owner_pid;

static DWORD open_broker(SC_HANDLE *service) {
    SC_HANDLE scm = OpenSCManagerW(NULL, NULL, SC_MANAGER_CONNECT);
    if (!scm) return failure();
    *service = OpenServiceW(scm, OA_SERVICE, OA_CLIENT_RIGHTS);
    DWORD rc = *service ? ERROR_SUCCESS : failure();
    CloseServiceHandle(scm);
    return rc;
}

static DWORD query(SC_HANDLE handle, SERVICE_STATUS_PROCESS *state) {
    DWORD bytes;
    return QueryServiceStatusEx(handle, SC_STATUS_PROCESS_INFO, (BYTE*)state, sizeof *state, &bytes)
        ? ERROR_SUCCESS : failure();
}

static DWORD check_driver(Operation op) {
    Binding binding;
    DWORD rc = read_binding(&binding);
    return rc ? rc : device_action(&binding, op);
}

int __cdecl oa_radio_check(void) {
    SC_HANDLE handle = NULL;
    DWORD rc = open_broker(&handle);
    if (rc) return (int)rc;
    SERVICE_STATUS_PROCESS state;
    rc = query(handle, &state);
    CloseServiceHandle(handle);
    if (rc) return (int)rc;
    if (state.dwCurrentState != SERVICE_STOPPED) return ERROR_BUSY;
    return (int)check_driver(CheckWindows);
}

static DWORD command(DWORD code) {
    SERVICE_STATUS info;
    return ControlService(lease, code, &info) ? ERROR_SUCCESS : failure();
}

static DWORD finish(void) {
    if (!lease) return ERROR_SUCCESS;
    ULONGLONG deadline = GetTickCount64()+50000;
    DWORD rc;
    bool requested = false;
    for (;;) {
        SERVICE_STATUS_PROCESS state;
        rc = query(lease, &state);
        if (rc) break;
        if (state.dwCurrentState == SERVICE_STOPPED) {
            rc = check_driver(CheckWindows);
            break;
        }
        if (state.dwCurrentState == SERVICE_RUNNING && !requested) {
            if (owner_pid && owner_pid != state.dwProcessId) { rc = ERROR_BUSY; break; }
            rc = command(SERVICE_CONTROL_STOP);
            if (rc && rc!=ERROR_SERVICE_NOT_ACTIVE && rc!=ERROR_SERVICE_CANNOT_ACCEPT_CTRL) break;
            requested = !rc;
        }
        if (GetTickCount64() >= deadline) { rc = ERROR_TIMEOUT; break; }
        Sleep(50);
    }
    CloseServiceHandle(lease);
    lease = NULL;
    owner_pid = 0;
    return rc;
}

static DWORD begin(void) {
    if (lease) return ERROR_BUSY;
    DWORD rc = (DWORD)oa_radio_check();
    if (rc) return rc;
    SC_HANDLE handle;
    rc = open_broker(&handle);
    if (rc) return rc;
    // If another process won the race, never signal its service.
    if (!StartServiceW(handle, 0, NULL)) {
        rc = failure();
        CloseServiceHandle(handle);
        return rc;
    }
    lease = handle;
    ULONGLONG deadline = GetTickCount64()+40000;
    for (;;) {
        SERVICE_STATUS_PROCESS state;
        rc = query(lease, &state);
        if (rc) break;
        if (state.dwCurrentState == SERVICE_RUNNING) {
            owner_pid = state.dwProcessId;
            rc = command(OA_CONTROL_PULSE);
            if (!rc) rc = check_driver(CheckExclusive);
            if (!rc) return ERROR_SUCCESS;
            break;
        }
        if (state.dwCurrentState == SERVICE_STOPPED) {
            rc = state.dwWin32ExitCode ? state.dwWin32ExitCode : ERROR_SERVICE_NOT_ACTIVE;
            CloseServiceHandle(lease);
            lease = NULL;
            DWORD restored = check_driver(CheckWindows);
            return restored ? restored : rc;
        }
        if (GetTickCount64() >= deadline) { rc = ERROR_TIMEOUT; break; }
        Sleep(50);
    }
    DWORD cleanup = finish();
    return cleanup ? cleanup : rc;
}

int __cdecl oa_radio_start(void) {
    AcquireSRWLockExclusive(&gate);
    DWORD rc = begin();
    ReleaseSRWLockExclusive(&gate);
    return (int)rc;
}

int __cdecl oa_radio_heartbeat(void) {
    AcquireSRWLockExclusive(&gate);
    SERVICE_STATUS_PROCESS state = {0};
    DWORD rc = lease ? query(lease, &state) : ERROR_SERVICE_NOT_ACTIVE;
    if (!rc) {
        rc = state.dwCurrentState == SERVICE_RUNNING && owner_pid == state.dwProcessId
           ? command(OA_CONTROL_PULSE) : ERROR_SERVICE_NOT_ACTIVE;
    }
    ReleaseSRWLockExclusive(&gate);
    return (int)rc;
}

int __cdecl oa_radio_stop(void) {
    AcquireSRWLockExclusive(&gate);
    DWORD rc = finish();
    ReleaseSRWLockExclusive(&gate);
    return (int)rc;
}

static DWORD elevate(const WCHAR *operation) {
    WCHAR app[MAX_PATH], args[256], sid[192];
    DWORD n = GetModuleFileNameW(NULL, app, ARRAYSIZE(app));
    if (!n || n >= ARRAYSIZE(app)) return ERROR_BAD_PATHNAME;
    WCHAR *file = wcsrchr(app, L'\\');
    if (!file || FAILED(StringCchCopyW(file+1, ARRAYSIZE(app)-(size_t)(file+1-app), OA_PROGRAM)))
        return ERROR_BAD_PATHNAME;
    DWORD attr = GetFileAttributesW(app);
    if (attr == INVALID_FILE_ATTRIBUTES) return failure();
    if (attr & (FILE_ATTRIBUTE_DIRECTORY|FILE_ATTRIBUTE_REPARSE_POINT)) return ERROR_INVALID_NAME;
    DWORD rc = user_sid(sid, ARRAYSIZE(sid));
    if (rc) return rc;
    if (FAILED(StringCchPrintfW(args, ARRAYSIZE(args), L"%s %s", operation, sid))) return ERROR_INVALID_PARAMETER;
    SHELLEXECUTEINFOW request = {0};
    request.cbSize = sizeof request;
    request.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
    request.lpVerb = L"runas";
    request.lpFile = app;
    request.lpParameters = args;
    request.nShow = SW_HIDE;
    if (!ShellExecuteExW(&request)) return failure();
    if (!request.hProcess) return ERROR_INVALID_HANDLE;
    if (WaitForSingleObject(request.hProcess, INFINITE)!=WAIT_OBJECT_0 ||
        !GetExitCodeProcess(request.hProcess, &rc)) rc = failure();
    CloseHandle(request.hProcess);
    return rc;
}

int __cdecl oa_radio_setup(void) {
    int rc = oa_radio_check();
    if (rc != ERROR_SERVICE_DOES_NOT_EXIST) return rc;
    Binding supported;
    DWORD result = detect_device(&supported);
    if (!result) result = elevate(L"setup");
    return result ? (int)result : oa_radio_check();
}

int __cdecl oa_radio_restore(void) {
    DWORD rc = (DWORD)oa_radio_check();
    if (!rc) return 0;
    if (rc == ERROR_BUSY) return ERROR_BUSY;
    if (rc == ERROR_SERVICE_DOES_NOT_EXIST) {
        rc = check_driver(CheckWindows);
        if (!rc) return 0;
    }
    rc = elevate(L"restore");
    return rc ? (int)rc : (int)check_driver(CheckWindows);
}

int __cdecl oa_radio_remove(void) {
    int rc = oa_radio_check();
    if (rc) return rc;
    // Skip the elevation prompt for a helper owned by the earlier app.
    // The elevated process repeats this check before any modification.
    ServicePaths paths;
    rc = (int)service_paths(&paths);
    if (rc) return rc;
    WCHAR marker[MAX_PATH];
    if (FAILED(StringCchPrintfW(marker, ARRAYSIZE(marker), L"%s\\native-v1.txt", paths.folder)))
        return ERROR_FILENAME_EXCED_RANGE;
    DWORD attr = GetFileAttributesW(marker);
    if (attr == INVALID_FILE_ATTRIBUTES || (attr & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT)))
        return ERROR_REVISION_MISMATCH;
    return (int)elevate(L"remove");
}
