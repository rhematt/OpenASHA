// SPDX-License-Identifier: MIT
// A standard Windows Installer wizard. Navigation, tab order and defaults
// are explicit, and removal requires a separate confirmation page.
#include "database.h"

static const struct {
    const char *name, *title, *first, *primary, *cancel;
} pages[] = {
    {"Welcome", "Install " APP, "Next", "Next", "Cancel"},
    {"License", "Open source license", "LicenseText", "Next", "Cancel"},
    {"Review", "Ready to install", "Back", "Install", "Cancel"},
    {"Maintenance", "Change " APP, "Repair", "Repair", "Cancel"},
    {"ConfirmRepair", "Repair " APP, "Back", "Repair", "Cancel"},
    {"ConfirmRemove", "Remove " APP, "Back", "Back", "Cancel"},
    {"Progress", "Applying changes", "Cancel", "Cancel", "Cancel"},
    {"Complete", "Setup complete", "Finish", "Finish", "Finish"},
    {"Cancelled", "Setup cancelled", "Finish", "Finish", "Finish"},
    {"Failed", "Setup could not finish", "Finish", "Finish", "Finish"}
};

static void note(const char *page, const char *key, int y, const char *message) {
    row("%s\t%s\tText\t20\t%d\t338\t40\t131079\t\t%s\t\t", page,key,y,message);
}

static void button(const char *page, const char *key, int x, const char *title, const char *next) {
    row("%s\t%s\tPushButton\t%d\t224\t72\t21\t3\t\t%s\t%s\t",page,key,x,title,next);
}

static void navigation(const char *page, const char *key, const char *text) {
    button(page, "Back", 112, "< &Back", key);
    button(page, key, 190, text, "Cancel");
    button(page, "Cancel", 274, "Cancel", !strcmp(page,"License") ? "LicenseText" : "Back");
}

static void event(const char *page, const char *key, const char *action, const char *value, int order) {
    row("%s\t%s\t%s\t%s\t1\t%d",page,key,action,value,order);
}

static void license(void) {
    FILE *file;
    if (fopen_s(&file,"..\\package\\LICENSE.txt","rb")) fail("Read LICENSE.txt");
    char rtf[8192] = "{\\rtf1\\ansi\\deff0{\\fonttbl{\\f0\\fnil Segoe UI;}}\\fs19 ";
    size_t pos = strlen(rtf);
    for (int c; (c=fgetc(file))!=EOF;) {
        if (c=='\r') continue;
        if (pos+8 >= sizeof rtf) fail("License exceeds installer limit");
        if (c=='\n') { memcpy(rtf+pos, "\\par ", 5); pos+=5; continue; }
        if (c < 32 || c > 126) fail("Expected ASCII MIT license");
        if (c=='\\' || c=='{' || c=='}') rtf[pos++]='\\';
        rtf[pos++]=(char)c;
    }
    if (ferror(file) || fclose(file)) fail("Read LICENSE.txt");
    rtf[pos++]='}';
    rtf[pos]=0;
    row("License\tLicenseText\tScrollableText\t20\t60\t338\t142\t3\t\t%s\tBack\t",rtf);
}

void wizard(void) {
    static const char *errors[][3] = {
        {"A", "Cancel", "ErrorAbort"}, {"C", "Cancel", "ErrorCancel"}, {"I", "Ignore", "ErrorIgnore"},
        {"N", "No", "ErrorNo"}, {"O", "OK", "ErrorOk"}, {"R", "Retry", "ErrorRetry"}, {"Y", "Yes", "ErrorYes"}
    };
    table("TextStyle");
    row("Body\tSegoe UI\t10\t\t0");
    row("Heading\tSegoe UI\t15\t\t1");
    row("Lead\tSegoe UI\t11\t\t1");
    table("Dialog");
    for (size_t i=0; i<sizeof pages/sizeof *pages; ++i) {
        int flags = !strcmp(pages[i].name,"Progress") ? 5 : 3;
        row("%s\t50\t48\t378\t258\t%d\t[ProductName] Setup\t%s\t%s\t%s",
            pages[i].name, flags, pages[i].first, pages[i].primary, pages[i].cancel);
    }
    row("CancelDlg\t50\t48\t260\t90\t3\t[ProductName] Setup\tNo\tNo\tNo");
    row("ErrorDlg\t50\t48\t310\t146\t65539\t[ProductName] Setup\tA\tO\tC");
    table("Control");
    for (size_t i=0; i<sizeof pages/sizeof *pages; ++i) {
        const char *page=pages[i].name;
        row("%s\tBrand\tIcon\t18\t8\t29\t29\t7\t\tBrand\t\t",page);
        row("%s\tHeading\tText\t57\t13\t301\t26\t131079\t\t{\\Heading}%s\t\t",page,pages[i].title);
        row("%s\tHeaderRule\tLine\t0\t45\t378\t1\t7\t\t\t\t",page);
        row("%s\tFooterRule\tLine\t0\t211\t378\t1\t7\t\t\t\t",page);
    }
    note("Welcome","Intro",62,"{\\Lead}Windows 11 preview   /   " VERSION);
    note("Welcome","Install",99,"Install the preview for this Windows account. Your existing OpenASHA app, startup and saved hearing aids stay in place.");
    note("Welcome","Bluetooth",150,"This installer leaves Bluetooth running. Connecting later takes over the supported radio and pauses its other Bluetooth devices.");
    button("Welcome","Next",190,"&Next >","Cancel");
    button("Welcome","Cancel",274,"Cancel","Next");
    license();
    navigation("License","Next","&Next >");
    note("Review","Folder",63,"{\\Lead}Install folder");
    note("Review","Location",88,"[AppDir]");
    note("Review","Info",143,"Open OpenASHA Native from Start after installation. The app will request administrator approval only if it needs to install a radio helper.");
    navigation("Review","Install","&Install");
    note("Maintenance","Instructions",62,"Choose Repair to reinstall files, or Remove to uninstall this preview.");
    note("Maintenance","Data",127,"Your saved hearing aids and the Bluetooth helper are kept separately.");
    button("Maintenance","Repair",112,"&Repair...","Remove");
    button("Maintenance","Remove",190,"Re&move...","Cancel");
    button("Maintenance","Cancel",274,"Cancel","Repair");
    note("ConfirmRepair","RepairInfo",70,"Close the app before restoring its files and Start menu shortcut. Your hearing aid pairings and settings stay in place.");
    navigation("ConfirmRepair","Repair","&Repair");
    note("ConfirmRemove","RemoveInfo",70,"Turn off startup in OpenASHA Native, stop playback and exit the app before continuing.");
    note("ConfirmRemove","Keep",130,"Removal keeps your settings, saved hearing aids and Bluetooth helper. Your original OpenASHA installation is unaffected.");
    navigation("ConfirmRemove","Remove","Re&move");
    note("Progress","Hint",65,"Windows Installer is updating the preview for this account.");
    note("Progress","Action",111,"");
    row("Progress\tMeter\tProgressBar\t20\t159\t338\t12\t65543\t\tSetup progress\t\t");
    button("Progress","Cancel",274,"Cancel","Cancel");
    note("Complete","Done",70,"Windows Installer completed your changes. If you installed the preview, open OpenASHA Native from Start.");
    note("Cancelled","Info",70,"Setup was cancelled. Choose Close to exit.");
    note("Failed","Info",70,"Close OpenASHA Native and try again. If the issue persists, check the Windows Installer log.");
    button("Complete","Finish",274,"&Finish","Finish");
    button("Cancelled","Finish",274,"&Close","Finish");
    button("Failed","Finish",274,"&Close","Finish");
    row("CancelDlg\tQuestion\tText\t15\t14\t230\t32\t131079\t\tCancel setup?\t\t");
    row("CancelDlg\tYes\tPushButton\t97\t55\t70\t21\t3\t\t&Yes\tNo\t");
    row("CancelDlg\tNo\tPushButton\t175\t55\t70\t21\t3\t\t&No\tYes\t");
    row("ErrorDlg\tErrorText\tText\t15\t14\t280\t89\t131079\t\t[ErrorText]\t\t");
    for (size_t i=0; i<7; ++i)
        row("ErrorDlg\t%s\tPushButton\t120\t113\t70\t21\t3\t\t%s\t%s\t",
            errors[i][0], errors[i][1], errors[(i+1)%7][0]);
    table("ControlEvent");
    event("Welcome","Next","NewDialog","License",1);
    event("License","Back","NewDialog","Welcome",1);
    event("License","Next","NewDialog","Review",1);
    event("Review","Back","NewDialog","License",1);
    event("Review","Install","EndDialog","Return",1);
    event("Maintenance","Repair","NewDialog","ConfirmRepair",1);
    event("Maintenance","Remove","NewDialog","ConfirmRemove",1);
    event("ConfirmRepair","Back","NewDialog","Maintenance",1);
    event("ConfirmRepair","Repair","ReinstallMode","amus",1);
    event("ConfirmRepair","Repair","Reinstall","ALL",2);
    event("ConfirmRepair","Repair","EndDialog","Return",3);
    event("ConfirmRemove","Back","NewDialog","Maintenance",1);
    event("ConfirmRemove","Remove","Remove","ALL",1);
    event("ConfirmRemove","Remove","EndDialog","Return",2);
    for (size_t i=0; i<sizeof pages/sizeof *pages; ++i) {
        if (!strcmp(pages[i].cancel, "Cancel"))
            event(pages[i].name,"Cancel","SpawnDialog","CancelDlg",1);
        else event(pages[i].name,"Finish","EndDialog","Return",1);
    }
    event("CancelDlg","No","EndDialog","Return",1);
    event("CancelDlg","Yes","EndDialog","Exit",1);
    for (size_t i=0; i<7; ++i) event("ErrorDlg",errors[i][0],"EndDialog",errors[i][2],1);
    table("EventMapping");
    row("Progress\tAction\tActionText\tText");
    row("Progress\tMeter\tSetProgress\tProgress");
}
