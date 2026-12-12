// SPDX-License-Identifier: MIT
#include "internal.h"
#include <sddl.h>

DWORD user_sid(WCHAR *output, size_t length) {
    HANDLE token;
    if (!OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &token)) return failure();
    union {
        TOKEN_USER user;
        BYTE bytes[sizeof(TOKEN_USER)+SECURITY_MAX_SID_SIZE];
    } data;
    DWORD needed;
    LPWSTR sid = NULL;
    DWORD rc = ERROR_SUCCESS;
    if (!GetTokenInformation(token, TokenUser, &data, sizeof data, &needed) ||
        !ConvertSidToStringSidW(data.user.User.Sid, &sid)) rc = failure();
    else {
        if (FAILED(StringCchCopyW(output, length, sid))) rc = ERROR_INSUFFICIENT_BUFFER;
        LocalFree(sid);
    }
    CloseHandle(token);
    return rc;
}
