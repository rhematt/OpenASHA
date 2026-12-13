// SPDX-License-Identifier: MIT
#pragma once
#define WIN32_LEAN_AND_MEAN
#define UNICODE
#define _UNICODE
#define _WIN32_WINNT 0x0A00
#include <windows.h>
#include <cfgmgr32.h>
#include <strsafe.h>
#include <stdbool.h>
#include <wchar.h>

#define OA_SERVICE L"OpenASHA.Radio"
#define OA_PROGRAM L"OpenASHA.Radio.exe"
#define OA_CONTROL_PULSE 128
#define OA_RESTORE_ONLY L"restore-owned"
#define OA_RECOVERY_RESOURCE 201
#define OA_CLIENT_RIGHTS (SERVICE_QUERY_STATUS|SERVICE_START|SERVICE_STOP|SERVICE_USER_DEFINED_CONTROL)

typedef struct {
    WCHAR folder[MAX_PATH];
    WCHAR exe[MAX_PATH];
    WCHAR binding[MAX_PATH];
} ServicePaths;

typedef struct {
    WCHAR node[MAX_DEVICE_ID_LEN];
    WCHAR inf[16];
} Binding;

typedef enum {
    CheckWindows, CheckExclusive, CheckOEM, CheckWinUSB, TakeRadio, RestoreRadio,
    CheckOwned, RecoverOwned
} Operation;

static inline DWORD failure(void) {
    DWORD code = GetLastError();
    return code ? code : ERROR_GEN_FAILURE;
}
DWORD service_paths(ServicePaths *paths);
DWORD read_binding(Binding *binding);
DWORD device_action(const Binding *binding, Operation operation);
DWORD detect_device(Binding *binding);
DWORD wait_online(const Binding *binding, Operation state);
DWORD user_sid(WCHAR *output, size_t length);
DWORD broker_dispatch(void);
DWORD administer(int argc, WCHAR **argv);
