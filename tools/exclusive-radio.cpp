// SPDX-License-Identifier: MIT
// Select the existing OEM driver or Microsoft's inbox WinUSB for the
// specific MediaTek Bluetooth function recorded during setup.
#define UNICODE
#define _UNICODE
#include <windows.h>
#include <shellapi.h>
#include <shlobj.h>
#include <setupapi.h>
#include <newdev.h>
#include <initguid.h>
#include <devpkey.h>
#include <cfgmgr32.h>
#include <cstddef>
#include <cstdio>
#include <cwchar>
#include <string>
#include <vector>
#pragma comment(lib,"setupapi.lib")
#pragma comment(lib,"newdev.lib")
#pragma comment(lib,"cfgmgr32.lib")
#pragma comment(lib,"shell32.lib")
#pragma comment(lib,"ole32.lib")

static const wchar_t hardwareId[] = L"USB\\VID_0489&PID_E0F5&MI_00";
static std::wstring instance, originalInf;
static DWORD lastFailure;

static int error(const wchar_t* operation, DWORD code = GetLastError())
{
    lastFailure = code;
    fwprintf(stderr, L"%ls failed (Windows 0x%08lX).\n", operation, code);
    return 1;
}

static std::wstring prop(DEVINST node, const DEVPROPKEY& key)
{
    DEVPROPTYPE type = 0;
    wchar_t value[MAX_PATH]{};
    ULONG size = sizeof(value);
    if (CM_Get_DevNode_PropertyW(node, &key, &type, reinterpret_cast<BYTE*>(value), &size, 0)
        != CR_SUCCESS || type != DEVPROP_TYPE_STRING) return {};
    return value;
}

static bool supportedInstance(const std::wstring& id)
{
    const std::wstring prefix = std::wstring(hardwareId) + L'\\';
    return id.size() > prefix.size() && id.size() < MAX_DEVICE_ID_LEN &&
           !_wcsnicmp(id.c_str(), prefix.c_str(), prefix.size()) &&
           id.find_first_not_of(L"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_&\\")
                == std::wstring::npos;
}

static bool publishedInf(const std::wstring& name)
{
    return name.size() >= 8 && name.size() <= 15 && !_wcsnicmp(name.c_str(), L"oem", 3)
        && !_wcsicmp(name.c_str() + name.size() - 4, L".inf")
        && name.find_first_not_of(L"0123456789", 3) == name.size() - 4;
}

static bool loadBinding()
{
    PWSTR base = nullptr;
    if (FAILED(SHGetKnownFolderPath(FOLDERID_ProgramFilesX64, KF_FLAG_DEFAULT, nullptr, &base)))
        return false;
    const std::wstring path = std::wstring(base) + L"\\OpenASHA Radio\\binding.txt";
    CoTaskMemFree(base);
    HANDLE file = CreateFileW(path.c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr, OPEN_EXISTING,
                             FILE_FLAG_OPEN_REPARSE_POINT, nullptr);
    if (file == INVALID_HANDLE_VALUE) return false;
    BY_HANDLE_FILE_INFORMATION info{};
    char data[512]{};
    DWORD count = 0;
    const bool read = GetFileInformationByHandle(file, &info) &&
                      !(info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) &&
                      !info.nFileSizeHigh && info.nFileSizeLow < sizeof(data) &&
                      ReadFile(file, data, sizeof(data), &count, nullptr) &&
                      count == info.nFileSizeLow;
    CloseHandle(file);
    if (!read) return false;
    std::string record(data, count);
    const auto split = record.find('\n');
    if (split == std::string::npos ||
        record.find_first_not_of("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_&\\.\n") != std::string::npos)
        return false;
    instance.assign(record.begin(), record.begin() + static_cast<std::ptrdiff_t>(split));
    originalInf.assign(record.begin() + static_cast<std::ptrdiff_t>(split + 1), record.end());
    return supportedInstance(instance) && publishedInf(originalInf);
}

static bool selectDriver(HDEVINFO set, SP_DEVINFO_DATA& dev, bool generic, SP_DRVINFO_DATA_W& selected)
{
    SP_DEVINSTALL_PARAMS_W params{};
    params.cbSize = sizeof(params);
    // The current node has the Bluetooth class. Build the generic list on the
    // classless information set, then inherit it on this one device as documented.
    auto listOwner = generic ? nullptr : &dev;
    if (!SetupDiGetDeviceInstallParamsW(set, listOwner, &params)) return false;
    wchar_t windows[MAX_PATH]{};
    if (!GetWindowsDirectoryW(windows, MAX_PATH)) return false;
    const wchar_t* inf = generic ? L"winusb.inf" : originalInf.c_str();
    if (swprintf_s(params.DriverPath, L"%ls\\INF\\%ls", windows, inf) < 0) return false;
    params.Flags |= DI_ENUMSINGLEINF;
    if (generic) params.FlagsEx |= DI_FLAGSEX_ALLOWEXCLUDEDDRVS;
    if (!SetupDiSetDeviceInstallParamsW(set, listOwner, &params)) return false;
    const DWORD list = generic ? SPDIT_CLASSDRIVER : SPDIT_COMPATDRIVER;
    if (!SetupDiBuildDriverInfoList(set, listOwner, list)) return false;
    if (generic && !SetupDiOpenDeviceInfoW(set, instance.c_str(), nullptr, DIOD_INHERIT_CLASSDRVS, &dev)) return false;
    for (DWORD i = 0;; ++i) {
        SP_DRVINFO_DATA_W candidate{};
        candidate.cbSize = sizeof(candidate);
        if (!SetupDiEnumDriverInfoW(set, &dev, list, i, &candidate)) return false;
        DWORD bytes = 0;
        SetupDiGetDriverInfoDetailW(set, &dev, &candidate, nullptr, 0, &bytes);
        if (bytes < sizeof(SP_DRVINFO_DETAIL_DATA_W)) continue;
        std::vector<BYTE> buffer(bytes);
        auto detail = reinterpret_cast<SP_DRVINFO_DETAIL_DATA_W*>(buffer.data());
        detail->cbSize = sizeof(*detail);
        if (!SetupDiGetDriverInfoDetailW(set, &dev, &candidate, detail, bytes, nullptr)) return false;
        const wchar_t* basename = wcsrchr(detail->InfFileName, L'\\');
        if (!basename || _wcsicmp(basename + 1, inf)) continue;
        if (_wcsicmp(detail->SectionName, generic ? L"WINUSB" : L"MTKBT_A2_3")) continue;
        if (_wcsicmp(detail->HardwareID, generic ? L"USB\\MS_COMP_WINUSB" : hardwareId)) continue;
        wprintf(L"Windows offered %ls [%ls] from %ls\n", basename+1, detail->SectionName, candidate.ProviderName);
        selected = candidate;
        return true;
    }
}

// Own exactly one per-device application GUID. Preserve other values and refuse
// to overwrite any existing registration. Retrying after interruption is safe.
static int appInterface(HDEVINFO set, SP_DEVINFO_DATA& dev, bool add)
{
    HKEY key = SetupDiOpenDevRegKey(set, &dev, DICS_FLAG_GLOBAL, 0, DIREG_DEV, KEY_QUERY_VALUE | KEY_SET_VALUE);
    if (key == INVALID_HANDLE_VALUE) return error(L"Open device parameters");
    DWORD type = 0, bytes = 0;
    const wchar_t value[] = L"DeviceInterfaceGUIDs";
    const wchar_t data[] = L"{8DA29B65-F5B4-4B03-9203-0CD582BC2714}\0";
    LONG rc = RegQueryValueExW(key, value, nullptr, &type, nullptr, &bytes);
    if (rc == ERROR_FILE_NOT_FOUND) {
        rc = add ? RegSetValueExW(key, value, 0, REG_MULTI_SZ, reinterpret_cast<const BYTE*>(data), sizeof(data)) : ERROR_SUCCESS;
    } else if (rc == ERROR_SUCCESS) {
        wchar_t current[_countof(data)]{};
        if (type != REG_MULTI_SZ || bytes != sizeof(data)) {
            rc = add ? ERROR_ALREADY_EXISTS : ERROR_SUCCESS;
        } else {
            rc = RegQueryValueExW(key, value, nullptr, &type, reinterpret_cast<BYTE*>(current), &bytes);
            if (rc == ERROR_SUCCESS) {
                if (memcmp(data, current, sizeof(data))) rc = add ? ERROR_ALREADY_EXISTS : ERROR_SUCCESS;
                else if (!add) rc = RegDeleteValueW(key, value);
            }
        }
    }
    RegCloseKey(key);
    return rc ? error(L"Register or release OpenASHA interface", rc) : 0;
}

static int run(HDEVINFO set, SP_DEVINFO_DATA& dev, const std::wstring& mode)
{
    const auto inf = prop(dev.DevInst, DEVPKEY_Device_DriverInfPath);
    const auto service = prop(dev.DevInst, DEVPKEY_Device_Service);
    ULONG status = 0, problem = 0;
    bool started = CM_Get_DevNode_Status(&status, &problem, dev.DevInst, 0) == CR_SUCCESS && (status & DN_STARTED);
    wprintf(L"MediaTek function: %ls, service %ls, %ls.\n", inf.c_str(), service.c_str(), started ? L"started" : L"stopped");
    const bool original = !_wcsicmp(inf.c_str(), originalInf.c_str()) && !_wcsicmp(service.c_str(), L"BTHUSB");
    const bool winusb = !_wcsicmp(inf.c_str(), L"winusb.inf") && !_wcsicmp(service.c_str(), L"WinUSB");
    if (mode == L"original") return original && started ? 0 : 1;
    if (mode == L"exclusive") {
        GUID app = {0x8da29b65,0xf5b4,0x4b03,{0x92,0x03,0x0c,0xd5,0x82,0xbc,0x27,0x14}};
        ULONG chars = 0;
        return winusb && started && CM_Get_Device_Interface_List_SizeW(&chars, &app, const_cast<wchar_t*>(instance.c_str()),
                   CM_GET_DEVICE_INTERFACE_LIST_PRESENT) == CR_SUCCESS && chars > 1 ? 0 : 1;
    }
    if (mode == L"restore" && original && started) return appInterface(set, dev, false);
    const bool generic = mode == L"check-winusb" || mode == L"switch";
    if (mode == L"switch" && (!original || !started)) return error(L"Expected original started driver", ERROR_INVALID_STATE);
    if (mode == L"restore" && !original && !winusb && !inf.empty()) return error(L"Unexpected current driver", ERROR_INVALID_STATE);
    SP_DRVINFO_DATA_W selected{};
    if (!selectDriver(set, dev, generic, selected)) return error(generic ? L"Find inbox WinUSB node" : L"Find original OEM node");
    if (mode == L"check-winusb" || mode == L"check-oem") return 0;
    if (generic && appInterface(set, dev, true)) return 1;
    BOOL reboot = FALSE;
    if (!DiInstallDevice(nullptr, set, &dev, &selected, 0, &reboot)) return error(L"Install selected driver");
    if (!generic && appInterface(set, dev, false)) return 1;
    if (reboot) return error(L"Windows requested a reboot; no reboot was performed", ERROR_SUCCESS_REBOOT_REQUIRED);
    return 0;
}

static int deviceAction(const std::wstring& mode)
{
    HDEVINFO set = SetupDiCreateDeviceInfoList(nullptr, nullptr);
    if (set == INVALID_HANDLE_VALUE) return error(L"Create device list");
    SP_DEVINFO_DATA dev{};
    dev.cbSize = sizeof(dev);
    int result = SetupDiOpenDeviceInfoW(set, instance.c_str(), nullptr, 0, &dev) ? run(set, dev, mode) : error(L"Open exact MediaTek device");
    SetupDiDestroyDeviceInfoList(set);
    return result;
}

[[maybe_unused]] static bool waitFor(const wchar_t* mode)
{
    for (int attempt=0; attempt<15; ++attempt) {
        if (deviceAction(mode)==0) return true;
        Sleep(1000);
    }
    return false;
}

static int detect()
{
    HDEVINFO devices = SetupDiGetClassDevsW(nullptr, L"USB", nullptr, DIGCF_ALLCLASSES | DIGCF_PRESENT);
    if (devices == INVALID_HANDLE_VALUE) return error(L"Enumerate present USB functions");
    size_t matches = 0;
    std::wstring discoveredInstance, discoveredInf;
    for (DWORD index=0;; ++index) {
        SP_DEVINFO_DATA node{};
        node.cbSize=sizeof(node);
        if (!SetupDiEnumDeviceInfo(devices, index, &node)) {
            const DWORD code = GetLastError();
            SetupDiDestroyDeviceInfoList(devices);
            if (code != ERROR_NO_MORE_ITEMS) return error(L"Enumerate USB function", code);
            break;
        }
        wchar_t id[MAX_DEVICE_ID_LEN]{};
        if (CM_Get_Device_IDW(node.DevInst, id, _countof(id), 0) != CR_SUCCESS || !supportedInstance(id))
            continue;
        ++matches;
        if (_wcsicmp(prop(node.DevInst, DEVPKEY_Device_Service).c_str(), L"BTHUSB")) continue;
        ULONG status=0, problem=0;
        if (CM_Get_DevNode_Status(&status,&problem,node.DevInst,0)!=CR_SUCCESS || !(status & DN_STARTED))
            continue;
        const auto inf=prop(node.DevInst, DEVPKEY_Device_DriverInfPath);
        if (publishedInf(inf)) {
            discoveredInstance = id;
            discoveredInf = inf;
        }
    }
    if (matches!=1 || discoveredInstance.empty())
        return error(L"Expected one supported MediaTek function with an active OEM Bluetooth driver", ERROR_DEVICE_NOT_AVAILABLE);
    instance=discoveredInstance;
    originalInf=discoveredInf;
    if (deviceAction(L"check-oem") || deviceAction(L"check-winusb")) return 1;
    wprintf(L"BINDING_INSTANCE=%ls\nBINDING_INF=%ls\n",instance.c_str(),originalInf.c_str());
    return 0;
}

#ifndef OPENASHA_SERVICE
static int elevate(const std::wstring& arguments)
{
    wchar_t app[MAX_PATH]{};
    DWORD n = GetModuleFileNameW(nullptr, app, MAX_PATH);
    if (!n || n >= MAX_PATH) return error(L"Locate radio helper");
    SHELLEXECUTEINFOW request{};
    request.cbSize = sizeof(request);
    request.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
    request.lpVerb = L"runas";
    request.lpFile = app;
    request.lpParameters = arguments.c_str();
    request.nShow = SW_SHOWNORMAL;
    if (!ShellExecuteExW(&request)) return error(L"Administrator request");
    DWORD code = 1;
    if (WaitForSingleObject(request.hProcess, INFINITE)==WAIT_OBJECT_0) GetExitCodeProcess(request.hProcess, &code);
    CloseHandle(request.hProcess);
    return static_cast<int>(code);
}

int wmain(int argc, wchar_t** argv)
{
    SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
    if (argc!=2) return 2;
    std::wstring mode=argv[1];
    if (mode==L"detect") return detect();
    if (mode==L"request-restore") return elevate(L"restore");
    if (mode!=L"original" && mode!=L"exclusive" && mode!=L"restore") return 2;
    if (!loadBinding()) return error(L"Read OpenASHA radio binding. Run setup first",ERROR_INVALID_DATA);
    if (mode!=L"restore") return deviceAction(mode);
    // Restoration is authorized through the explicit Windows elevation prompt.
    // An active broker owns the binding and handles its own restoration.
    SC_HANDLE scm=OpenSCManagerW(nullptr,nullptr,SC_MANAGER_CONNECT);
    if (!scm) return error(L"Check Bluetooth service");
    SC_HANDLE broker=OpenServiceW(scm,L"OpenASHA.Radio",SERVICE_QUERY_STATUS);
    const DWORD missing=broker ? NO_ERROR : GetLastError();
    SERVICE_STATUS status{};
    const bool idle=broker ? QueryServiceStatus(broker,&status) && status.dwCurrentState==SERVICE_STOPPED
                           : missing==ERROR_SERVICE_DOES_NOT_EXIST;
    if (broker) CloseServiceHandle(broker);
    CloseServiceHandle(scm);
    if (!idle) return error(L"Stop OpenASHA and wait for the service to stop first",ERROR_BUSY);
    return deviceAction(mode);
}
#endif
