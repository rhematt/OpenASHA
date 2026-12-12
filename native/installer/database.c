// SPDX-License-Identifier: MIT
// Build-time only. No package registration, installation or custom actions.
// Run only in the private staging directory created by package.cmd.
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <objbase.h>
#include <msi.h>
#include <msiquery.h>
#include <strsafe.h>
#include "database.h"
#include "schema.h"

static MSIHANDLE db;
static FILE *rows;
static const char *current;
static WCHAR here[MAX_PATH];

void fail(const char *message) {
    fprintf(stderr, "Package error in %s: %s\n", current ? current : "database", message);
    MsiCloseAllHandles();
    exit(1);
}

static void checked(UINT rc) {
    if (rc == ERROR_SUCCESS) return;
    MSIHANDLE err = MsiGetLastErrorRecord();
    if (err) {
        char text[1024];
        DWORD count = sizeof text;
        if (!MsiFormatRecordA(0, err, text, &count)) fprintf(stderr, "%s\n", text);
        MsiCloseHandle(err);
    }
    fprintf(stderr, "Windows Installer error %u\n", rc);
    fail("Windows Installer operation failed");
}

// One table at a time. The staging directory is never shipped.
void table(const char *name) {
    if (rows) {
        if (fclose(rows)) fail("Cannot finish table");
        rows = NULL;
        checked(MsiDatabaseImportW(db, here, L"table.idt"));
    }
    current = name;
    if (!name) return;
    for (size_t i=0; i<ARRAYSIZE(schemas); ++i) {
        if (strcmp(name,schemas[i].name)) continue;
        if (fopen_s(&rows,"table.idt","wb")) fail("Cannot create table");
        fprintf(rows, "%s\r\n%s\r\n%s\t%s\r\n",
                schemas[i].fields, schemas[i].types, name, schemas[i].keys);
        return;
    }
    fail("Unknown table");
}

void row(const char *format, ...) {
    va_list args;
    va_start(args, format);
    int result = vfprintf(rows, format, args);
    va_end(args);
    if (result < 0 || fputs("\r\n", rows) == EOF) fail("Write failed");
}

static void stream(const char *query, const char *name, const char *path) {
    MSIHANDLE view, record = MsiCreateRecord(2);
    checked(MsiDatabaseOpenViewA(db, query, &view));
    checked(MsiRecordSetStringA(record, 1, name));
    checked(MsiRecordSetStreamA(record, 2, path));
    checked(MsiViewExecute(view, record));
    checked(MsiViewClose(view));
    MsiCloseHandle(record);
    MsiCloseHandle(view);
}

static void summary(void) {
    GUID id;
    WCHAR guid[40];
    MSIHANDLE info;
    if (FAILED(CoCreateGuid(&id)) || !StringFromGUID2(&id, guid, ARRAYSIZE(guid))) fail("Package code");
    checked(MsiGetSummaryInformationA(db, NULL, 12, &info));
    checked(MsiSummaryInfoSetPropertyA(info, PID_CODEPAGE, VT_I2, 1252, NULL, NULL));
    checked(MsiSummaryInfoSetPropertyA(info, PIDSI_TITLE, VT_LPSTR, 0, NULL, "Installation Database"));
    checked(MsiSummaryInfoSetPropertyA(info, PIDSI_SUBJECT, VT_LPSTR, 0, NULL, APP));
    checked(MsiSummaryInfoSetPropertyA(info, PIDSI_AUTHOR, VT_LPSTR, 0, NULL, "OpenASHA contributors"));
    checked(MsiSummaryInfoSetPropertyA(info, PIDSI_TEMPLATE, VT_LPSTR, 0, NULL, "x64;1033"));
    checked(MsiSummaryInfoSetPropertyW(info, PIDSI_REVNUMBER, VT_LPSTR, 0, NULL, guid));
    checked(MsiSummaryInfoSetPropertyA(info, PIDSI_PAGECOUNT, VT_I4, 500, NULL, NULL));
    // 2 = compressed, 8 = per-user with no elevation.
    checked(MsiSummaryInfoSetPropertyA(info, PIDSI_WORDCOUNT, VT_I4, 10, NULL, NULL));
    checked(MsiSummaryInfoPersist(info));
    MsiCloseHandle(info);
}

static void metadata(void) {
    table("Property");
    row("ProductName\t" APP);
    row("ProductVersion\t" VERSION);
    row("ProductCode\t" PRODUCT);
    row("ProductLanguage\t1033");
    row("Manufacturer\tOpenASHA contributors");
    row("UpgradeCode\t" UPGRADE);
    row("ARPPRODUCTICON\tHearing.ico");
    row("INSTALLLEVEL\t1");
    row("DefaultUIFont\tBody");
    row("ErrorDialog\tErrorDlg");
    row("SecureCustomProperties\tOA_OLDER;OA_NEWER;OA_BUILD");
    table("Upgrade");
    row(UPGRADE "\t\t" VERSION "\t\t0\t\tOA_OLDER");
    row(UPGRADE "\t" VERSION "\t\t\t258\t\tOA_NEWER");
    table("AppSearch");
    row("OA_BUILD\tWinBuild");
    // AppSearch always queries Signature. Leave it empty because WinBuild
    // is a raw registry value rather than a file signature.
    table("Signature");
    table("RegLocator");
    row("WinBuild\t2\tSOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\tCurrentBuildNumber\t18");
    table("LaunchCondition");
    row("NOT ALLUSERS\tThis package installs for the current Windows user.");
    row("Installed OR (VersionNT64 AND OA_BUILD >= 22000)\tThis package requires Windows 11 x64.");
    row("Installed OR NOT OA_NEWER\tA newer native preview is already installed.");
    table("Directory");
    row("TARGETDIR\t\tSourceDir");
    row("LocalAppDataFolder\tTARGETDIR\t.");
    row("Programs\tLocalAppDataFolder\tPrograms");
    row("AppDir\tPrograms\tOANATIVE|" APP);
    row("ProgramMenuFolder\tTARGETDIR\t.");
    table("Feature");
    row("App\t\t" APP "\tInstall for this user.\t1\t1\tAppDir\t0");
    table("Component");
    row("Payload\t{70DFDC39-59AB-4DBC-8441-766E1CD176BC}\tAppDir\t260\t\tHasFiles");
    row("Menu\t{A91B94F0-934D-4853-BD7A-038BA709BD7A}\tProgramMenuFolder\t260\t\tHasMenu");
    table("FeatureComponents");
    row("App\tPayload");
    row("App\tMenu");
    table("Registry");
    row("HasFiles\t1\tSoftware\\OpenASHA\\NativeInstaller\tFiles\t#1\tPayload");
    row("HasMenu\t1\tSoftware\\OpenASHA\\NativeInstaller\tMenu\t#1\tMenu");
    table("Shortcut");
    row("Launch\tProgramMenuFolder\tOANATIVE|" APP "\tMenu\t[#AppExe]\t\tOpen the native preview.\t\tHearing.ico\t0\t1\tAppDir");
    table("MsiShortcutProperty");
    row("NativeID\tLaunch\tSystem.AppUserModel.ID\tOpenASHA.Project.Native");
}

static void initial(void) {
    row("FindRelatedProducts\tNOT Installed\t25");
    row("AppSearch\t\t50");
    row("LaunchConditions\t\t100");
    row("CostInitialize\t\t800");
    row("FileCost\t\t900");
    row("CostFinalize\t\t1000");
}

static void sequences(void) {
    table("InstallExecuteSequence");
    initial();
    row("InstallValidate\t\t1400");
    row("InstallInitialize\t\t1500");
    row("RemoveExistingProducts\tOA_OLDER\t1510");
    row("ProcessComponents\t\t1600");
    row("UnpublishFeatures\t\t1800");
    row("RemoveRegistryValues\t\t2600");
    row("RemoveShortcuts\t\t3200");
    row("RemoveFiles\t\t3500");
    row("RemoveFolders\t\t3600");
    row("InstallFiles\t\t4000");
    row("CreateShortcuts\t\t4500");
    row("WriteRegistryValues\t\t5000");
    row("RegisterUser\t\t6000");
    row("RegisterProduct\t\t6100");
    row("PublishFeatures\t\t6300");
    row("PublishProduct\t\t6400");
    row("InstallFinalize\t\t6600");
    table("AdminExecuteSequence");
    row("CostInitialize\t\t800");
    row("FileCost\t\t900");
    row("CostFinalize\t\t1000");
    row("InstallValidate\t\t1400");
    row("InstallInitialize\t\t1500");
    row("InstallAdminPackage\t\t3900");
    row("InstallFiles\t\t4000");
    row("InstallFinalize\t\t6600");
    table("InstallUISequence");
    initial();
    row("Welcome\tNOT Installed AND UILevel = 5\t1200");
    row("Maintenance\tInstalled AND NOT REMOVE AND NOT REINSTALL AND UILevel = 5\t1210");
    row("Progress\tUILevel = 5\t1280");
    row("ExecuteAction\t\t1300");
    row("Complete\tUILevel = 5\t-1");
    row("Cancelled\tUILevel = 5\t-2");
    row("Failed\tUILevel = 5\t-3");
}

static const struct { const char *key, *file, *compact; } files[] = {
    {"AppExe", "OpenASHA.exe", "OPENASHA.EXE"},
    {"RadioExe", "OpenASHA.Radio.exe", "OARADIO.EXE"},
    {"Readme", "README.txt", "README.TXT"},
    {"LicenseText", "LICENSE.txt", "LICENSE.TXT"},
    {"ThirdParty", "THIRD_PARTY.txt", "THIRDP.TXT"}
};

static void payload(bool prepare) {
    FILE *ddf = NULL;
    if (prepare) {
        if (fopen_s(&ddf, "payload.ddf", "wb")) fail("Cannot create cabinet instructions");
        fputs(".OPTION EXPLICIT\r\n.Set CabinetNameTemplate=payload.cab\r\n"
              ".Set DiskDirectoryTemplate=.\r\n.Set MaxDiskSize=0\r\n.Set MaxCabinetSize=0\r\n"
              ".Set Cabinet=ON\r\n.Set Compress=ON\r\n.Set CompressionType=MSZIP\r\n", ddf);
    } else table("File");
    for (size_t i=0; i<ARRAYSIZE(files); ++i) {
        WIN32_FILE_ATTRIBUTE_DATA info;
        char path[MAX_PATH];
        if (FAILED(StringCchPrintfA(path, ARRAYSIZE(path), "..\\package\\%s", files[i].file)) ||
            !GetFileAttributesExA(path, GetFileExInfoStandard, &info) || info.nFileSizeHigh ||
            !info.nFileSizeLow || info.nFileSizeLow>INT_MAX ||
            (info.dwFileAttributes & (FILE_ATTRIBUTE_REPARSE_POINT|FILE_ATTRIBUTE_DIRECTORY))) {
            fail(files[i].file);
        }
        if (prepare) fprintf(ddf, "\"%s\" %s\r\n", path, files[i].key);
        else {
            char version[80] = "";
            if (strstr(files[i].file, ".exe")) {
                DWORD length = sizeof version;
                checked(MsiGetFileVersionA(path, version, &length, NULL, NULL));
                if (strcmp(version, VERSION ".0")) fail("Binary and installer versions differ");
            }
            row("%s\tPayload\t%s|%s\t%lu\t%s\t\t16384\t%u",
                files[i].key, files[i].compact, files[i].file, info.nFileSizeLow, version, (unsigned)i+1);
        }
    }
    if (prepare) {
        if (fclose(ddf)) fail("Cabinet instructions");
        return;
    }
    table("Media");
    row("1\t%u\t\t#payload.cab\t\t", (unsigned)ARRAYSIZE(files));
    table("Icon");
    table("Binary");
    table(NULL);
    stream("INSERT INTO `Binary` (`Name`,`Data`) VALUES (?, ?)", "Brand", "icon.ico");
    stream("INSERT INTO `Icon` (`Name`,`Data`) VALUES (?, ?)", "Hearing.ico", "icon.ico");
    stream("INSERT INTO `_Streams` (`Name`,`Data`) VALUES (?, ?)", "payload.cab", "payload.cab");
}

int main(int argc, char **argv) {
    if (argc == 2 && !strcmp(argv[1],"prepare")) { payload(true); return 0; }
    if (argc != 2 || strcmp(argv[1],"assemble")) return 2;
    DWORD length = GetCurrentDirectoryW(ARRAYSIZE(here), here);
    if (!length || length >= ARRAYSIZE(here)) fail("Build path too long");
    checked(MsiOpenDatabaseA("preview.msi", MSIDBOPEN_CREATE, &db));
    summary();
    metadata();
    sequences();
    wizard();
    payload(false);
    // Catch missing search columns before a package can reach a user.
    MSIHANDLE view = 0;
    checked(MsiDatabaseOpenViewW(db,
        L"SELECT FileName, MinVersion, MaxVersion, MinSize, MaxSize, MinDate, MaxDate, Languages "
        L"FROM Signature WHERE Signature = 'WinBuild'", &view));
    checked(MsiViewExecute(view, 0));
    MsiCloseHandle(view);
    checked(MsiDatabaseCommit(db));
    MsiCloseHandle(db);
    return 0;
}
