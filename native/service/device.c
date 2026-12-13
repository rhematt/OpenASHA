// SPDX-License-Identifier: MIT
// Restrict driver transitions to the USB function and the two exact INF
// sections confirmed on the supported adapter. Never change the entire class.
#include "internal.h"
#include <shlobj.h>
#include <setupapi.h>
#include <newdev.h>
#include <initguid.h>
#include <devpkey.h>

#define OA_ID L"USB\\VID_0489&PID_E0F5&MI_00"
static const WCHAR prefix[] = OA_ID L"\\";
static const WCHAR app_ids[] = L"{8DA29B65-F5B4-4B03-9203-0CD582BC2714}\0";

DWORD service_paths(ServicePaths *paths) {
    PWSTR base = NULL;
    HRESULT hr = SHGetKnownFolderPath(&FOLDERID_ProgramFilesX64, KF_FLAG_DEFAULT, NULL, &base);
    if (FAILED(hr)) return ERROR_PATH_NOT_FOUND;
    hr = StringCchPrintfW(paths->folder, MAX_PATH, L"%s\\OpenASHA Radio", base);
    CoTaskMemFree(base);
    if (FAILED(hr) ||
        FAILED(StringCchPrintfW(paths->exe, MAX_PATH, L"%s\\radio-service.exe", paths->folder)) ||
        FAILED(StringCchPrintfW(paths->binding, MAX_PATH, L"%s\\binding.txt", paths->folder)))
        return ERROR_FILENAME_EXCED_RANGE;
    return ERROR_SUCCESS;
}

static bool supported(const WCHAR *id) {
    const size_t stem = ARRAYSIZE(prefix)-1;
    if (_wcsnicmp(id, prefix, stem) || !id[stem] || wcslen(id) >= MAX_DEVICE_ID_LEN) return false;
    return !id[stem+wcsspn(id+stem, L"0123456789_&abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ")];
}

static bool published(const WCHAR *inf) {
    const size_t length = wcslen(inf);
    return length >= 8 && length < 16 && !_wcsnicmp(inf, L"oem", 3)
        && wcsspn(inf+3, L"0123456789") == length-7 && !_wcsicmp(inf+length-4, L".inf");
}

DWORD read_binding(Binding *binding) {
    ServicePaths paths;
    DWORD rc = service_paths(&paths);
    if (rc) return rc;
    DWORD attr = GetFileAttributesW(paths.folder);
    if (attr == INVALID_FILE_ATTRIBUTES) return failure();
    if (!(attr & FILE_ATTRIBUTE_DIRECTORY) || (attr & FILE_ATTRIBUTE_REPARSE_POINT))
        return ERROR_INVALID_DATA;
    HANDLE file = CreateFileW(paths.binding, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING,
                              FILE_FLAG_OPEN_REPARSE_POINT, NULL);
    if (file == INVALID_HANDLE_VALUE) return failure();
    BY_HANDLE_FILE_INFORMATION info;
    DWORD count = 0;
    char bytes[512];
    bool valid = GetFileInformationByHandle(file, &info)
        && !(info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT)
        && !info.nFileSizeHigh && info.nFileSizeLow < sizeof bytes
        && ReadFile(file, bytes, sizeof bytes, &count, NULL) && count == info.nFileSizeLow;
    CloseHandle(file);
    if (!valid) return ERROR_INVALID_DATA;
    WCHAR record[ARRAYSIZE(bytes)];
    for (DWORD i=0; i<count; ++i) {
        if (bytes[i] <= 0) return ERROR_INVALID_DATA;
        record[i] = (WCHAR)bytes[i];
    }
    record[count] = 0;
    WCHAR *inf = wcschr(record, L'\n');
    if (!inf) return ERROR_INVALID_DATA;
    *inf++ = 0;
    if (!supported(record) || !published(inf)) return ERROR_INVALID_DATA;
    StringCchCopyW(binding->node, ARRAYSIZE(binding->node), record);
    StringCchCopyW(binding->inf, ARRAYSIZE(binding->inf), inf);
    return ERROR_SUCCESS;
}

static bool property(DEVINST dev, const DEVPROPKEY *key, WCHAR out[MAX_PATH]) {
    DEVPROPTYPE type;
    ULONG length = sizeof(WCHAR)*MAX_PATH;
    return CM_Get_DevNode_PropertyW(dev, key, &type, (BYTE*)out, &length, 0)==CR_SUCCESS
        && type==DEVPROP_TYPE_STRING && length >= sizeof(WCHAR) && !out[length/sizeof(WCHAR)-1];
}
static bool started(DEVINST dev) {
    ULONG status, problem;
    return CM_Get_DevNode_Status(&status, &problem, dev, 0)==CR_SUCCESS && (status & DN_STARTED);
}

static DWORD select_driver(HDEVINFO devices, SP_DEVINFO_DATA *dev, const Binding *binding,
                           bool generic, SP_DRVINFO_DATA_W *selected) {
    // Build the WinUSB class list on the classless set, then inherit it for
    // just this node. OEM selection instead requires a compatible driver.
    SP_DEVINSTALL_PARAMS_W params = {0};
    params.cbSize = sizeof params;
    PSP_DEVINFO_DATA owner = generic ? NULL : dev;
    if (!SetupDiGetDeviceInstallParamsW(devices, owner, &params)) return failure();
    const WCHAR *inf = generic ? L"winusb.inf" : binding->inf;
    WCHAR windows[MAX_PATH];
    UINT count = GetWindowsDirectoryW(windows, ARRAYSIZE(windows));
    if (!count || count >= ARRAYSIZE(windows) ||
        FAILED(StringCchPrintfW(params.DriverPath, ARRAYSIZE(params.DriverPath), L"%s\\INF\\%s", windows, inf)))
        return ERROR_PATH_NOT_FOUND;
    params.Flags |= DI_ENUMSINGLEINF;
    if (generic) params.FlagsEx |= DI_FLAGSEX_ALLOWEXCLUDEDDRVS;
    DWORD list = generic ? SPDIT_CLASSDRIVER : SPDIT_COMPATDRIVER;
    if (!SetupDiSetDeviceInstallParamsW(devices, owner, &params) ||
        !SetupDiBuildDriverInfoList(devices, owner, list)) return failure();
    if (generic && !SetupDiOpenDeviceInfoW(devices, binding->node, NULL, DIOD_INHERIT_CLASSDRVS, dev))
        return failure();
    for (DWORD i = 0;; ++i) {
        SP_DRVINFO_DATA_W candidate = {0};
        candidate.cbSize = sizeof candidate;
        if (!SetupDiEnumDriverInfoW(devices, dev, list, i, &candidate)) return failure();
        DWORD bytes = 0;
        SetupDiGetDriverInfoDetailW(devices, dev, &candidate, NULL, 0, &bytes);
        if (bytes < sizeof(SP_DRVINFO_DETAIL_DATA_W)) continue;
        PSP_DRVINFO_DETAIL_DATA_W detail = HeapAlloc(GetProcessHeap(), HEAP_ZERO_MEMORY, bytes);
        if (!detail) return ERROR_NOT_ENOUGH_MEMORY;
        detail->cbSize = sizeof *detail;
        DWORD rc = ERROR_SUCCESS;
        bool match = false;
        if (!SetupDiGetDriverInfoDetailW(devices, dev, &candidate, detail, bytes, NULL)) {
            rc = failure();
        } else {
            const WCHAR *base = wcsrchr(detail->InfFileName, L'\\');
            match = base && !_wcsicmp(base+1, inf)
                && !_wcsicmp(detail->SectionName, generic ? L"WINUSB" : L"MTKBT_A2_3")
                && !_wcsicmp(detail->HardwareID, generic ? L"USB\\MS_COMP_WINUSB" : OA_ID);
        }
        HeapFree(GetProcessHeap(), 0, detail);
        if (rc) return rc;
        if (match) { *selected = candidate; return ERROR_SUCCESS; }
    }
}

static DWORD app_interface(HDEVINFO devices, SP_DEVINFO_DATA *dev, bool add, bool inspect) {
    HKEY key = SetupDiOpenDevRegKey(devices, dev, DICS_FLAG_GLOBAL, 0, DIREG_DEV,
                                    inspect ? KEY_QUERY_VALUE : KEY_QUERY_VALUE | KEY_SET_VALUE);
    if (key == (HKEY)INVALID_HANDLE_VALUE) return failure();
    static const WCHAR name[] = L"DeviceInterfaceGUIDs";
    WCHAR current[ARRAYSIZE(app_ids)] = {0};
    DWORD type = 0, bytes = sizeof current;
    LONG rc = RegQueryValueExW(key, name, NULL, &type, (BYTE*)current, &bytes);
    bool match = !rc && type == REG_MULTI_SZ && bytes == sizeof app_ids &&
                 !memcmp(current, app_ids, bytes);
    if (inspect) {
        rc = match ? ERROR_SUCCESS : ERROR_INVALID_STATE;
    } else if (rc == ERROR_FILE_NOT_FOUND) {
        rc = add ? RegSetValueExW(key, name, 0, REG_MULTI_SZ, (const BYTE*)app_ids, sizeof app_ids)
                 : ERROR_SUCCESS;
    } else if (rc == ERROR_SUCCESS || rc == ERROR_MORE_DATA) {
        // Never overwrite a registration or remove another application's IDs.
        if (!match)
            rc = add ? ERROR_ALREADY_EXISTS : ERROR_SUCCESS;
        else if (!add) rc = RegDeleteValueW(key, name);
    }
    RegCloseKey(key);
    return (DWORD)rc;
}

static DWORD operate(HDEVINFO devices, SP_DEVINFO_DATA *dev, const Binding *binding, Operation op) {
    WCHAR inf[MAX_PATH] = {0}, service[MAX_PATH] = {0};
    bool got_inf = property(dev->DevInst, &DEVPKEY_Device_DriverInfPath, inf);
    bool got_service = property(dev->DevInst, &DEVPKEY_Device_Service, service);
    bool running = started(dev->DevInst);
    bool original = got_inf && got_service && !_wcsicmp(inf, binding->inf) && !_wcsicmp(service, L"BTHUSB");
    bool usb = got_inf && got_service && !_wcsicmp(inf,L"winusb.inf") && !_wcsicmp(service,L"WinUSB");
    if (op == CheckWindows) return original && running ? ERROR_SUCCESS : ERROR_DEVICE_NOT_AVAILABLE;
    if (op == CheckExclusive) {
        GUID app = {0x8da29b65,0xf5b4,0x4b03,{0x92,0x03,0x0c,0xd5,0x82,0xbc,0x27,0x14}};
        ULONG chars = 0;
        return usb && running && CM_Get_Device_Interface_List_SizeW(&chars, &app, (PWSTR)binding->node,
            CM_GET_DEVICE_INTERFACE_LIST_PRESENT)==CR_SUCCESS && chars > 1 ? ERROR_SUCCESS : ERROR_NOT_READY;
    }
    if (op == CheckOwned || op == RecoverOwned) {
        // A generic USB driver alone does not establish ownership. Restrict
        // automatic repair to this installation's node and exact registration.
        if (!usb) return ERROR_INVALID_STATE;
        DWORD owned = app_interface(devices, dev, false, true);
        if (owned || op == CheckOwned) return owned;
    } else if (op == RestoreRadio) {
        if (original && running) return app_interface(devices, dev, false, false);
        if (!original && !usb) {
            ULONG status, problem;
            // Missing properties alone are not proof of an unbound driver.
            if (got_inf || got_service ||
                CM_Get_DevNode_Status(&status, &problem, dev->DevInst, 0) != CR_SUCCESS ||
                !(status & DN_HAS_PROBLEM) || problem != CM_PROB_FAILED_INSTALL)
                return ERROR_INVALID_STATE;
        }
    } else if (op != CheckWinUSB && op != CheckOEM && op != TakeRadio) {
        return ERROR_INVALID_PARAMETER;
    } else if (!original || !running) return ERROR_INVALID_STATE;
    bool generic = op == CheckWinUSB || op == TakeRadio;
    SP_DRVINFO_DATA_W selected = {0};
    DWORD rc = select_driver(devices, dev, binding, generic, &selected);
    if (rc || op == CheckWinUSB || op == CheckOEM) return rc;
    if (generic && (rc = app_interface(devices, dev, true, false)) != 0) return rc;
    BOOL reboot = FALSE;
    if (!DiInstallDevice(NULL, devices, dev, &selected, 0, &reboot)) return failure();
    if (!generic && (rc = app_interface(devices, dev, false, false)) != 0) return rc;
    return reboot ? ERROR_SUCCESS_REBOOT_REQUIRED : ERROR_SUCCESS;
}

DWORD device_action(const Binding *binding, Operation op) {
    HDEVINFO devices = SetupDiCreateDeviceInfoList(NULL, NULL);
    if (devices == INVALID_HANDLE_VALUE) return failure();
    SP_DEVINFO_DATA dev = {0};
    dev.cbSize = sizeof dev;
    DWORD rc = SetupDiOpenDeviceInfoW(devices, binding->node, NULL, 0, &dev)
             ? operate(devices, &dev, binding, op) : failure();
    SetupDiDestroyDeviceInfoList(devices);
    return rc;
}

DWORD wait_online(const Binding *binding, Operation state) {
    DWORD rc;
    for (unsigned i=0; i<30; ++i) {
        rc = device_action(binding,state);
        if (!rc) return ERROR_SUCCESS;
        Sleep(500);
    }
    return ERROR_DEVICE_NOT_AVAILABLE;
}

DWORD detect_device(Binding *binding) {
    HDEVINFO devices = SetupDiGetClassDevsW(NULL, L"USB", NULL, DIGCF_ALLCLASSES | DIGCF_PRESENT);
    if (devices == INVALID_HANDLE_VALUE) return failure();
    DWORD matches = 0, rc = ERROR_SUCCESS;
    bool active = false;
    for (DWORD i = 0;; ++i) {
        SP_DEVINFO_DATA dev = {0};
        dev.cbSize = sizeof dev;
        if (!SetupDiEnumDeviceInfo(devices, i, &dev)) {
            rc = failure();
            if (rc == ERROR_NO_MORE_ITEMS) rc = ERROR_SUCCESS;
            break;
        }
        WCHAR id[MAX_DEVICE_ID_LEN];
        if (CM_Get_Device_IDW(dev.DevInst, id, ARRAYSIZE(id), 0)!=CR_SUCCESS || !supported(id)) continue;
        ++matches;
        WCHAR inf[MAX_PATH], service[MAX_PATH];
        if (!property(dev.DevInst, &DEVPKEY_Device_Service, service) || _wcsicmp(service, L"BTHUSB")
            || !started(dev.DevInst) || !property(dev.DevInst, &DEVPKEY_Device_DriverInfPath, inf)
            || !published(inf)) continue;
        StringCchCopyW(binding->node, ARRAYSIZE(binding->node), id);
        StringCchCopyW(binding->inf, ARRAYSIZE(binding->inf), inf);
        active = true;
    }
    SetupDiDestroyDeviceInfoList(devices);
    if (rc) return rc;
    if (matches != 1 || !active) return ERROR_DEVICE_NOT_AVAILABLE;
    rc = device_action(binding, CheckOEM);
    return rc ? rc : device_action(binding, CheckWinUSB);
}
