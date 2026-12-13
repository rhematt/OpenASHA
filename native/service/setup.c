// SPDX-License-Identifier: MIT
// Elevated maintenance is separate from the per-user MSI. The executable
// installs its own locked image, never an executable path supplied by IPC.
#include "internal.h"
#include <sddl.h>

static bool admin(void) {
    BYTE sid[SECURITY_MAX_SID_SIZE];
    DWORD size = sizeof sid;
    BOOL member = FALSE;
    return CreateWellKnownSid(WinBuiltinAdministratorsSid, NULL, sid, &size)
        && CheckTokenMembership(NULL, sid, &member) && member;
}

static DWORD descriptor(const WCHAR *pattern, const WCHAR *sid, PSECURITY_DESCRIPTOR *result) {
    WCHAR acl[512];
    if (FAILED(StringCchPrintfW(acl, ARRAYSIZE(acl), pattern, sid))) return ERROR_INVALID_PARAMETER;
    return ConvertStringSecurityDescriptorToSecurityDescriptorW(acl, SDDL_REVISION_1, result, NULL)
         ? NO_ERROR : failure();
}

static DWORD write_record(const WCHAR *path, SECURITY_ATTRIBUTES *acl, const char *bytes, DWORD size) {
    HANDLE file = CreateFileW(path, GENERIC_WRITE, 0, acl, CREATE_NEW, FILE_ATTRIBUTE_NORMAL, NULL);
    if (file == INVALID_HANDLE_VALUE) return failure();
    DWORD count = 0;
    DWORD rc = WriteFile(file, bytes, size, &count, NULL) && count == size && FlushFileBuffers(file)
        ? NO_ERROR : failure();
    CloseHandle(file);
    if (rc) DeleteFileW(path);
    return rc;
}

static DWORD install_image(const WCHAR *dest, SECURITY_ATTRIBUTES *acl) {
    WCHAR image[MAX_PATH];
    DWORD n = GetModuleFileNameW(NULL, image, ARRAYSIZE(image));
    if (!n || n >= ARRAYSIZE(image)) return ERROR_BAD_PATHNAME;
    HANDLE source = CreateFileW(image, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING,
                                FILE_FLAG_OPEN_REPARSE_POINT, NULL);
    if (source == INVALID_HANDLE_VALUE) return failure();
    BY_HANDLE_FILE_INFORMATION info;
    if (!GetFileInformationByHandle(source, &info) || (info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT)
        || info.nFileSizeHigh || !info.nFileSizeLow || info.nFileSizeLow > 16*1024*1024) {
        CloseHandle(source);
        return ERROR_INVALID_DATA;
    }
    char *buffer = HeapAlloc(GetProcessHeap(), 0, info.nFileSizeLow);
    DWORD count = 0, rc = ERROR_NOT_ENOUGH_MEMORY;
    if (buffer) {
        if (!ReadFile(source, buffer, info.nFileSizeLow, &count, NULL) || count != info.nFileSizeLow)
            rc = failure();
        else rc = write_record(dest, acl, buffer, count);
        HeapFree(GetProcessHeap(), 0, buffer);
    }
    CloseHandle(source);
    return rc;
}

static DWORD install(SC_HANDLE scm, const ServicePaths *paths, const WCHAR *sid,
                     const WCHAR *command, const WCHAR *marker) {
    Binding binding;
    DWORD rc = detect_device(&binding);
    if (rc) return rc;
    char record[512];
    if (FAILED(StringCchPrintfA(record, sizeof record, "%ls\n%ls", binding.node, binding.inf)))
        return ERROR_INVALID_DATA;
    PSECURITY_DESCRIPTOR folder_acl = NULL, file_acl = NULL, service_acl = NULL;
    SC_HANDLE service = NULL;
    bool folder = false;
    rc = descriptor(L"O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FRFX;;;%s)", sid, &folder_acl);
    if (!rc) rc = descriptor(L"O:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FRFX;;;%s)", sid, &file_acl);
    if (!rc) rc = descriptor(L"D:P(A;;0xf01ff;;;SY)(A;;0xf01ff;;;BA)(A;;0x134;;;%s)",sid,&service_acl);
    SECURITY_ATTRIBUTES dir = {sizeof dir, folder_acl, FALSE};
    SECURITY_ATTRIBUTES file = {sizeof file, file_acl, FALSE};
    if (!rc) {
        if (CreateDirectoryW(paths->folder, &dir)) folder = true;
        else rc = failure(); // Never modify an existing installation or folder.
    }
    if (!rc) rc = install_image(paths->exe, &file);
    if (!rc) rc = write_record(paths->binding, &file, record, (DWORD)strlen(record));
    if (!rc) rc = write_record(marker, &file, "native-1", 8);
    if (!rc) {
        service = CreateServiceW(scm, OA_SERVICE, L"OpenASHA Bluetooth radio helper",
            SERVICE_ALL_ACCESS, SERVICE_WIN32_OWN_PROCESS, SERVICE_DEMAND_START, SERVICE_ERROR_NORMAL,
            command, NULL, NULL, NULL, NULL, NULL);
        if (!service) rc = failure();
        else if (!SetServiceObjectSecurity(service, DACL_SECURITY_INFORMATION, service_acl)) {
            rc = failure();
            DeleteService(service);
        }
    }
    if (service) CloseServiceHandle(service);
    if (rc && folder) {
        DeleteFileW(marker);
        DeleteFileW(paths->binding);
        DeleteFileW(paths->exe);
        RemoveDirectoryW(paths->folder);
    }
    LocalFree(folder_acl);
    LocalFree(file_acl);
    LocalFree(service_acl);
    return rc;
}

static DWORD remove_native(const ServicePaths *paths, SC_HANDLE service, const WCHAR *command,
                           const WCHAR *marker, const Binding *binding, HANDLE *lock) {
    DWORD rc = device_action(binding, CheckWindows);
    if (rc) return rc;
    DWORD attr = GetFileAttributesW(marker);
    if (attr == INVALID_FILE_ATTRIBUTES || (attr & (FILE_ATTRIBUTE_DIRECTORY|FILE_ATTRIBUTE_REPARSE_POINT)))
        return ERROR_REVISION_MISMATCH;
    attr = GetFileAttributesW(paths->exe);
    if (attr == INVALID_FILE_ATTRIBUTES || (attr & (FILE_ATTRIBUTE_DIRECTORY|FILE_ATTRIBUTE_REPARSE_POINT)))
        return ERROR_INVALID_DATA;
    union { QUERY_SERVICE_CONFIGW config; BYTE bytes[8192]; } data;
    DWORD length;
    if (!QueryServiceConfigW(service, &data.config, sizeof data, &length)) return failure();
    if (_wcsicmp(command, data.config.lpBinaryPathName)) return ERROR_INVALID_DATA;
    WCHAR previous[MAX_PATH];
    if (FAILED(StringCchPrintfW(previous, MAX_PATH, L"%s\\radio-service.previous", paths->folder)))
        return ERROR_FILENAME_EXCED_RANGE;
    DWORD prior = GetFileAttributesW(previous);
    if (prior == INVALID_FILE_ATTRIBUTES) {
        if (GetLastError() != ERROR_FILE_NOT_FOUND) return failure();
    } else if (prior & (FILE_ATTRIBUTE_DIRECTORY|FILE_ATTRIBUTE_REPARSE_POINT)) {
        return ERROR_INVALID_DATA;
    }
    if (!DeleteService(service)) return failure();
    // Once marked for deletion the broker can no longer start. Close the
    // file before deleting it, so its parent can be removed immediately.
    CloseHandle(*lock);
    *lock = INVALID_HANDLE_VALUE;
    if (prior != INVALID_FILE_ATTRIBUTES && !DeleteFileW(previous)) return failure();
    if (!DeleteFileW(paths->exe) || !DeleteFileW(paths->binding) ||
        !DeleteFileW(marker) || !RemoveDirectoryW(paths->folder)) return failure();
    return ERROR_SUCCESS;
}

// One-time, same-account migration of an idle helper. The binding is held
// exclusively by the caller. No executable path comes from the command line.
static DWORD replace_helper(const ServicePaths *paths, SC_HANDLE service, const WCHAR *command,
                            const WCHAR *sid, const Binding *binding, bool rollback) {
    union { QUERY_SERVICE_CONFIGW config; BYTE bytes[8192]; } data;
    DWORD length;
    if (!QueryServiceConfigW(service, &data.config, sizeof data, &length)) return failure();
    if (_wcsicmp(command, data.config.lpBinaryPathName) ||
        data.config.dwServiceType != SERVICE_WIN32_OWN_PROCESS ||
        data.config.dwStartType != SERVICE_DEMAND_START ||
        _wcsicmp(data.config.lpServiceStartName, L"LocalSystem")) return ERROR_INVALID_DATA;
    if (device_action(binding, CheckWindows) && device_action(binding, CheckOwned))
        return ERROR_DEVICE_NOT_AVAILABLE;
    WCHAR staged[MAX_PATH], previous[MAX_PATH];
    if (FAILED(StringCchPrintfW(staged, MAX_PATH, L"%s\\radio-service.staging", paths->folder)) ||
        FAILED(StringCchPrintfW(previous, MAX_PATH, L"%s\\radio-service.previous", paths->folder)))
        return ERROR_FILENAME_EXCED_RANGE;
    DWORD attr = GetFileAttributesW(paths->exe);
    if (attr == INVALID_FILE_ATTRIBUTES || (attr & (FILE_ATTRIBUTE_DIRECTORY|FILE_ATTRIBUTE_REPARSE_POINT)))
        return ERROR_INVALID_DATA;
    if (rollback) {
        attr = GetFileAttributesW(previous);
        if (attr == INVALID_FILE_ATTRIBUTES || (attr & (FILE_ATTRIBUTE_DIRECTORY|FILE_ATTRIBUTE_REPARSE_POINT)))
            return ERROR_INVALID_DATA;
        return MoveFileExW(previous, paths->exe, MOVEFILE_REPLACE_EXISTING|MOVEFILE_WRITE_THROUGH)
            ? ERROR_SUCCESS : failure();
    }
    PSECURITY_DESCRIPTOR file_acl = NULL;
    DWORD rc = descriptor(L"O:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FRFX;;;%s)", sid, &file_acl);
    if (rc) return rc;
    SECURITY_ATTRIBUTES file = {sizeof file, file_acl, FALSE};
    rc = install_image(staged, &file);
    LocalFree(file_acl);
    if (rc) return rc;
    // Preserve the old image before the single same-directory rename. Never
    // overwrite an existing backup. No changes to service rights or startup.
    if (!CreateHardLinkW(previous, paths->exe, NULL)) rc = failure();
    else if (!MoveFileExW(staged, paths->exe, MOVEFILE_REPLACE_EXISTING|MOVEFILE_WRITE_THROUGH)) {
        rc = failure();
        DeleteFileW(previous);
    }
    if (rc) DeleteFileW(staged);
    return rc;
}

DWORD administer(int argc, WCHAR **argv) {
    // Compatible with a read-only request from the earlier release.
    if (argc==2 && !wcscmp(argv[1], L"original")) {
        Binding binding;
        DWORD rc = read_binding(&binding);
        return rc ? rc : device_action(&binding, CheckWindows);
    }
    if (argc != 3 || !admin()) return ERROR_ACCESS_DENIED;
    bool setup = !wcscmp(argv[1], L"setup"), remove_service = !wcscmp(argv[1], L"remove");
    bool rollback = !wcscmp(argv[1], L"rollback");
    bool updating = rollback || !wcscmp(argv[1], L"upgrade");
    if (!setup && !remove_service && !updating && wcscmp(argv[1], L"restore")) return ERROR_INVALID_PARAMETER;
    WCHAR sid[192], command[MAX_PATH+3], marker[MAX_PATH];
    DWORD rc = user_sid(sid, ARRAYSIZE(sid));
    if (rc || wcscmp(sid, argv[2])) return ERROR_ACCESS_DENIED;
    ServicePaths paths;
    rc = service_paths(&paths);
    if (rc) return rc;
    if (FAILED(StringCchPrintfW(command, ARRAYSIZE(command), L"\"%s\"", paths.exe)) ||
        FAILED(StringCchPrintfW(marker, ARRAYSIZE(marker), L"%s\\native-v1.txt", paths.folder)))
        return ERROR_FILENAME_EXCED_RANGE;

    SC_HANDLE scm = OpenSCManagerW(NULL, NULL, SC_MANAGER_CONNECT | (setup ? SC_MANAGER_CREATE_SERVICE : 0));
    if (!scm) return failure();
    DWORD access = SERVICE_QUERY_STATUS | (remove_service ? SERVICE_QUERY_CONFIG|DELETE : 0)
                 | (updating ? SERVICE_QUERY_CONFIG : 0);
    SC_HANDLE service = OpenServiceW(scm, OA_SERVICE, access);
    DWORD missing = service ? ERROR_SUCCESS : failure();
    if (!service && missing != ERROR_SERVICE_DOES_NOT_EXIST) rc = missing;
    else if (setup) rc = service ? ERROR_SERVICE_EXISTS : install(scm, &paths, sid, command, marker);
    else if ((remove_service || updating) && !service) rc = missing;
    else {
        SERVICE_STATUS state = {0};
        Binding binding;
        rc = read_binding(&binding);
        // The current and previous brokers must both open the protected
        // binding before switching. Exclude new readers during maintenance,
        // then check that no previous service generation owns the device.
        HANDLE lock = INVALID_HANDLE_VALUE;
        if (!rc) {
            lock = CreateFileW(paths.binding, GENERIC_READ, 0, NULL, OPEN_EXISTING,
                               FILE_FLAG_OPEN_REPARSE_POINT, NULL);
            if (lock == INVALID_HANDLE_VALUE) rc = failure();
        }
        if (!rc && service) {
            if (!QueryServiceStatus(service, &state)) rc = failure();
            else if (state.dwCurrentState != SERVICE_STOPPED) rc = ERROR_BUSY;
        }
        if (!rc && updating) rc = replace_helper(&paths, service, command, sid, &binding, rollback);
        else if (!rc && remove_service) rc = remove_native(&paths, service, command, marker, &binding, &lock);
        else if (!rc) {
            rc = device_action(&binding, RestoreRadio);
            if (!rc) rc = wait_online(&binding, CheckWindows);
        }
        if (lock != INVALID_HANDLE_VALUE) CloseHandle(lock);
    }
    if (service) CloseServiceHandle(service);
    CloseServiceHandle(scm);
    return rc;
}
