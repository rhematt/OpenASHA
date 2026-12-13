// SPDX-License-Identifier: MIT
// Native window lifetime and accessibility. The Rust model owns navigation,
// state and the meaning of each command. No radio I/O runs on the UI thread.
#define UNICODE
#define _UNICODE
#define COBJMACROS
#define WIN32_LEAN_AND_MEAN
#define _WIN32_WINNT 0x0A00
#include <windows.h>
#include <sddl.h>
#include <shellapi.h>
#include <wincrypt.h>
#include <objbase.h>
#include <commctrl.h>
#include <shlobj.h>
#include <shobjidl.h>
#include <dwmapi.h>
#include <uxtheme.h>
#include <xinput.h>
#include <strsafe.h>
#include <stdlib.h>
#include <math.h>
#include <wchar.h>
#include <wctype.h>
#include "commands.h"

enum { TEXT, MUTED, BRAND, OK, WARN, BAD, BG, PANEL, LINE, ONBRAND, SOFT, HOVER, ONWARN };
enum { CLICK=WM_APP+7, TRAY=WM_APP+8, ACTIVATE=WM_APP+9 };
enum { TICK=0, CLOSE_APP=1, EXIT_APP, ESCAPE, REDRAW, ENDING };
typedef struct { HWND hwnd; int dpi; HFONT fonts[7]; HBRUSH brush; } Page;
static Page mainPage,quick;
static BOOL editing;
int oa_web_start(HWND, HWND, const char*, int);
void oa_web_resize(HWND);
void oa_web_focus(HWND);
void oa_web_action(int);
void oa_web_state(const WCHAR*);
void oa_web_stop(void);
void oa_render(const WCHAR* json,int edit){editing=edit; oa_web_state(json);}
static COLORREF colors[13];
static BOOL dark,highContrast,hideMin,modal;
static UINT reborn;
static NOTIFYICONDATAW tray;
static HINSTANCE instance;
static int currentLamp=-1;
static HANDLE singleton;
static int scaled(Page *p,int n){return MulDiv(n,p->dpi,96);}
static double linearChannel(int component){
    double s=component/255.0;
    return s<=0.04045?s/12.92:pow((s+0.055)/1.055,2.4);
}
static void palette(void){
    DWORD light=1,sz=sizeof(light);
    HIGHCONTRASTW h={sizeof(h)};
    SystemParametersInfo(SPI_GETHIGHCONTRAST,sizeof(h),&h,0);
    highContrast=(h.dwFlags&HCF_HIGHCONTRASTON)!=0;
    RegGetValue(HKEY_CURRENT_USER,L"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",L"AppsUseLightTheme",RRF_RT_REG_DWORD,NULL,&light,&sz);
    dark=!light && !highContrast;
    const COLORREF lightColors[]={RGB(26,26,26),RGB(90,90,90),RGB(0,95,184),RGB(15,107,59),RGB(134,78,0),RGB(177,41,49),
        RGB(243,243,243),RGB(255,255,255),RGB(210,210,210),RGB(255,255,255),RGB(236,236,236),RGB(246,246,246),RGB(255,255,255)};
    const COLORREF darkColors[]={RGB(250,250,250),RGB(196,196,196),RGB(96,205,255),RGB(92,218,150),RGB(255,196,90),RGB(255,142,142),
        RGB(32,32,32),RGB(43,43,43),RGB(72,72,72),RGB(12,12,12),RGB(58,58,58),RGB(55,55,55),RGB(45,14,17)};
    CopyMemory(colors,dark?darkColors:lightColors,sizeof(colors));
    DWORD accent=0;
    if(!highContrast && RegGetValue(HKEY_CURRENT_USER,L"Software\\Microsoft\\Windows\\DWM",L"AccentColor",RRF_RT_REG_DWORD,NULL,&accent,&sz)==ERROR_SUCCESS){
        // Use the Windows accent, with enough contrast for text on the accent
        // button and selected sign-in option (at least 4.5:1 on SOFT).
        int r=GetRValue(accent),g=GetGValue(accent),b=GetBValue(accent);
        for(int i=0;i<16;i++){
            double y=0.2126*linearChannel(r)+0.7152*linearChannel(g)+0.0722*linearChannel(b);
            if(dark?y>=0.37:y<=0.14)break;
            int target=dark?255:0;
            r=(r*7+target)/8;g=(g*7+target)/8;b=(b*7+target)/8;
        }
        colors[BRAND]=RGB(r,g,b);
        colors[ONBRAND]=dark?RGB(12,12,12):RGB(255,255,255);
    }
    if(highContrast){
        int sys[]={COLOR_WINDOWTEXT,COLOR_WINDOWTEXT,COLOR_HIGHLIGHT,COLOR_WINDOWTEXT,COLOR_WINDOWTEXT,COLOR_HIGHLIGHT,COLOR_WINDOW,COLOR_WINDOW,COLOR_WINDOWTEXT,COLOR_HIGHLIGHTTEXT,COLOR_WINDOW,COLOR_WINDOW,COLOR_HIGHLIGHTTEXT};
        for(int i=0;i<13;i++) colors[i]=GetSysColor(sys[i]);
    }
}
static void fonts(Page *p){
    int size[]={14,13,16,24,19,16,22};
    for(int i=0;i<7;i++){
        if(p->fonts[i]) DeleteObject(p->fonts[i]);
        p->fonts[i]=CreateFont(-scaled(p,size[i]),0,0,0,i>=2&&i<=4?600:400,FALSE,FALSE,FALSE,DEFAULT_CHARSET,OUT_DEFAULT_PRECIS,CLIP_DEFAULT_PRECIS,CLEARTYPE_QUALITY,DEFAULT_PITCH,i>=5?L"Segoe Fluent Icons":L"Segoe UI");
    }
    if(p->brush)DeleteObject(p->brush);
    p->brush=CreateSolidBrush(colors[PANEL]);
    DwmSetWindowAttribute(p->hwnd,20,&dark,sizeof(dark));
}
static void box(HDC dc,RECT r,int radius,int bg,int edge){
    HGDIOBJ ob=SelectObject(dc,GetStockObject(DC_BRUSH)),op=SelectObject(dc,GetStockObject(DC_PEN));
    SetDCBrushColor(dc,colors[bg]);SetDCPenColor(dc,colors[edge]);
    if(radius>1)RoundRect(dc,r.left,r.top,r.right,r.bottom,radius,radius);
    else Rectangle(dc,r.left,r.top,r.right,r.bottom);
    SelectObject(dc,op);SelectObject(dc,ob);
}
static void textout(Page *p,HDC dc,RECT r,int font,int color,UINT flags,LPCWSTR text){
    HFONT old=SelectObject(dc,p->fonts[font]);
    SetBkMode(dc,TRANSPARENT);SetTextColor(dc,colors[color]);
    DrawText(dc,text,-1,&r,flags|DT_NOPREFIX|DT_END_ELLIPSIS);
    SelectObject(dc,old);
}
#include "desktop.h"
// WebView2 consumes key messages in its own process. Reuse the same resource
// table as TranslateAccelerator and dispatch asynchronously to the owner.
int oa_accelerator(UINT key,int repeated){
    ACCEL entries[32];
    int count=CopyAcceleratorTable(keys,entries,ARRAYSIZE(entries));
    BYTE modifiers=(GetKeyState(VK_CONTROL)<0?FCONTROL:0) |
        (GetKeyState(VK_SHIFT)<0?FSHIFT:0) | (GetKeyState(VK_MENU)<0?FALT:0);
    if(modal||menuTracking||GetForegroundWindow()!=mainPage.hwnd)return 0;
    for(int i=0;i<count;i++){
        if(entries[i].key==key && (entries[i].fVirt&(FCONTROL|FSHIFT|FALT))==modifiers){
            if(!repeated)PostMessage(mainPage.hwnd,WM_COMMAND,MAKEWPARAM(entries[i].cmd,1),0);
            return 1;
        }
    }
    return 0;
}
static void showMain(void){
    ShowWindow(quick.hwnd,SW_HIDE);
    ShowWindow(mainPage.hwnd,IsIconic(mainPage.hwnd)?SW_RESTORE:SW_SHOW);
    SetForegroundWindow(mainPage.hwnd);oa_web_focus(mainPage.hwnd);
}
static void showQuick(void){
    if(IsWindowVisible(quick.hwnd)){ ShowWindow(quick.hwnd,SW_HIDE);return; }
    POINT pos=anchor();
    MONITORINFO mon={sizeof(mon)};GetMonitorInfo(MonitorFromPoint(pos,MONITOR_DEFAULTTONEAREST),&mon);
    RECT a=mon.rcWork;
    int w=scaled(&quick,386),h=min(a.bottom-a.top,scaled(&quick,362));
    int x=max(a.left,min(a.right-w-10,pos.x-w/2)),y=max(a.top,min(a.bottom-h-10,pos.y-h-8));
    SetWindowPos(quick.hwnd,HWND_TOPMOST,x,y,w,h,SWP_SHOWWINDOW);
    SetForegroundWindow(quick.hwnd);
    oa_web_focus(quick.hwnd);
}
static LRESULT CALLBACK proc(HWND hwnd,UINT msg,WPARAM w,LPARAM l){
    Page *p=(Page*)GetWindowLongPtr(hwnd,GWLP_USERDATA);
    if(msg==WM_NCCREATE){p=((CREATESTRUCT*)l)->lpCreateParams;p->hwnd=hwnd;SetWindowLongPtr(hwnd,GWLP_USERDATA,(LONG_PTR)p);}
    if(!p)return DefWindowProc(hwnd,msg,w,l);
    if(p==&mainPage && reborn && msg==reborn){
        registered=FALSE;releaseTaskbar();syncTray();
        PostMessage(hwnd,CLICK,REDRAW,0);return 0;
    }
    if(p==&mainPage && taskbarCreated && msg==taskbarCreated){
        bindTaskbar();PostMessage(hwnd,CLICK,REDRAW,0);return 0;
    }
    switch(msg){
    case WM_MEASUREITEM:
        if(((MEASUREITEMSTRUCT*)l)->CtlType==ODT_MENU)return measureHeading((MEASUREITEMSTRUCT*)l);
        break;
    case WM_DRAWITEM:
        if(((DRAWITEMSTRUCT*)l)->CtlType==ODT_MENU)return paintHeading((DRAWITEMSTRUCT*)l);
        break;
    case WM_MENUCHAR:
        if(barBrush && (HMENU)l==GetMenu(hwnd)){
            for(UINT n=0;n<ARRAYSIZE(headings);n++)
                if(towupper(LOWORD(w))==headings[n].caption[1])return MAKELRESULT(n,MNC_EXECUTE);
        }else if(openPopup && (HMENU)l==openPopup){
            for(int n=0;n<GetMenuItemCount(openPopup) && n<(int)ARRAYSIZE(commands);n++){
                WCHAR *key=wcschr(commands[n].label,L'&');
                if(key && towupper(key[1])==towupper(LOWORD(w)) &&
                    !(GetMenuState(openPopup,n,MF_BYPOSITION)&(MF_DISABLED|MF_GRAYED)))
                    return MAKELRESULT(n,MNC_EXECUTE);
            }
        }
        break;
    case WM_PAINT:{PAINTSTRUCT ps;HDC dc=BeginPaint(hwnd,&ps);FillRect(dc,&ps.rcPaint,p->brush?p->brush:GetSysColorBrush(COLOR_WINDOW));EndPaint(hwnd,&ps);return 0;}
    case WM_SHOWWINDOW:oa_web_resize(hwnd);break;
    case WM_ERASEBKGND:return 1;
    case WM_CTLCOLORSTATIC:case WM_CTLCOLOREDIT:{
        SetBkColor((HDC)w,colors[PANEL]);SetTextColor((HDC)w,colors[TEXT]);return (LRESULT)p->brush;
    }
    case WM_SETTINGCHANGE:case WM_THEMECHANGED:case WM_SYSCOLORCHANGE:case WM_DWMCOLORIZATIONCOLORCHANGED:
        if(p->dpi){
            palette();fonts(p);
            if(p==&mainPage){releaseIcons();currentLamp=-1;styleBar(hwnd);}
            RedrawWindow(hwnd,NULL,NULL,RDW_INVALIDATE|RDW_ALLCHILDREN);
            PostMessage(hwnd,CLICK,REDRAW,0);
        }
        break;
    case WM_DPICHANGED:{
        RECT *r=(RECT*)l;p->dpi=HIWORD(w);fonts(p);
        if(p==&mainPage)styleBar(hwnd);
        SetWindowPos(hwnd,NULL,r->left,r->top,r->right-r->left,r->bottom-r->top,SWP_NOZORDER|SWP_NOACTIVATE);
        RedrawWindow(hwnd,NULL,NULL,RDW_INVALIDATE|RDW_ALLCHILDREN);
        PostMessage(hwnd,CLICK,REDRAW,0);break;
    }
    case WM_ACTIVATE:
        if(p==&quick&&LOWORD(w)==WA_INACTIVE)ShowWindow(hwnd,SW_HIDE);
        break;
    case WM_GETMINMAXINFO:
        if(p==&mainPage && p->dpi){
            MINMAXINFO *limits=(MINMAXINFO*)l;
            RECT minSize={0,0,scaled(p,508),scaled(p,320)};
            AdjustWindowRectExForDpi(&minSize,WS_OVERLAPPEDWINDOW,TRUE,WS_EX_APPWINDOW,p->dpi);
            limits->ptMinTrackSize.x=minSize.right-minSize.left+GetSystemMetricsForDpi(SM_CXVSCROLL,p->dpi);
            limits->ptMinTrackSize.y=minSize.bottom-minSize.top;
            return 0;
        }
        break;
    case WM_SIZE:
        oa_web_resize(hwnd);
        if(w==SIZE_MINIMIZED && p==&mainPage&&hideMin&&registered)ShowWindow(hwnd,SW_HIDE);
        else if(w!=SIZE_MINIMIZED&&p->dpi){
            RedrawWindow(hwnd,NULL,NULL,RDW_INVALIDATE|RDW_ALLCHILDREN);
            PostMessage(hwnd,CLICK,REDRAW,0);
        }
        break;
    case WM_ENTERMENULOOP:menuTracking=TRUE;break;
    case WM_EXITMENULOOP:
        if(openPopup)popupStyle(openPopup,FALSE);
        menuTracking=FALSE;
        break;
    case WM_INITMENUPOPUP:
        if(!HIWORD(l) && p==&mainPage){
            prepareMenu((HMENU)w);
            if(menuTracking)popupStyle((HMENU)w,TRUE);
        }
        break;
    case WM_UNINITMENUPOPUP:
        if(p==&mainPage)popupStyle((HMENU)w,FALSE);
        break;
    case WM_COMMAND:
        if(HIWORD(w)==THBN_CLICKED && !l){desktopCommand(LOWORD(w),stateFlags);return 0;}
        if(!l && p==&mainPage && HIWORD(w)<=1){menuAction(LOWORD(w));return 0;}
        if(HIWORD(w)==BN_CLICKED&&l){
            UINT id=LOWORD(w);
            if(id==CMD_PRIMARY||id==CMD_PHONE||id==CMD_MUTE||id==CMD_RETRY_PHONE)desktopCommand(id,stateFlags);
            else PostMessage(hwnd,CLICK,id,0);
            return 0;
        }
        break;
    case WM_CLOSE:if(p==&quick)ShowWindow(hwnd,SW_HIDE);else PostMessage(hwnd,CLICK,CLOSE_APP,0);return 0;
    case WM_QUERYENDSESSION:PostMessage(hwnd,CLICK,ENDING,0);return TRUE;
    case ACTIVATE:showMain();break;
    case TRAY:trayEvent(w,l);return 0;
    }
    return DefWindowProc(hwnd,msg,w,l);
}
static BOOL initPage(Page *p,int width,int height,DWORD style,DWORD ex){
    p->dpi=GetDpiForSystem();
    RECT client={0,0,scaled(p,width),scaled(p,height)},work;
    HMENU menu=p==&mainPage?LoadMenu(instance,MAKEINTRESOURCE(ID_MAIN)):NULL;
    if(p==&mainPage && !menu)return FALSE;
    AdjustWindowRectExForDpi(&client,style,menu!=NULL,ex,p->dpi);
    SystemParametersInfo(SPI_GETWORKAREA,0,&work,0);
    int w=client.right-client.left,h=min(work.bottom-work.top,client.bottom-client.top);
    HWND hwnd=CreateWindowEx(ex,L"OpenASHA.Native.Window",p==&quick?L"OpenASHA quick controls":L"OpenASHA  ·  Native preview",
        style|WS_CLIPCHILDREN,work.left+(work.right-work.left-w)/2,work.top+(work.bottom-work.top-h)/2,w,h,NULL,menu,instance,p);
    if(!hwnd)return FALSE;
    p->dpi=GetDpiForWindow(hwnd);fonts(p);
    int round=2;DwmSetWindowAttribute(hwnd,33,&round,sizeof(round));
    return TRUE;
}
int oa_user_sid(WCHAR *buf,UINT cap){
    HANDLE token=NULL;
    if(!OpenProcessToken(GetCurrentProcess(),TOKEN_QUERY,&token))return 0;
    union { TOKEN_USER user; BYTE bytes[sizeof(TOKEN_USER)+SECURITY_MAX_SID_SIZE]; } info;
    DWORD n=0; LPWSTR sid=NULL; int len=0;
    if(GetTokenInformation(token,TokenUser,&info,sizeof(info),&n) &&
       ConvertSidToStringSidW(info.user.User.Sid,&sid)){
        if(SUCCEEDED(StringCchCopyW(buf,cap,sid)))len=lstrlenW(buf);
        LocalFree(sid);
    }
    CloseHandle(token);return len;
}
int oa_init(int quietDuplicate,const char *html,int bytes){
    instance=GetModuleHandle(NULL);
    singleton=CreateMutex(NULL,FALSE,L"Local\\OpenASHA-Native-UI");
    if(!singleton)return -1;
    if(GetLastError()==ERROR_ALREADY_EXISTS){
        HWND other=FindWindow(L"OpenASHA.Native.Window",L"OpenASHA  ·  Native preview");
        if(other && !quietDuplicate)PostMessage(other,ACTIVATE,0,0);
        return 0;
    }
    INITCOMMONCONTROLSEX ic={sizeof(ic),ICC_STANDARD_CLASSES|ICC_BAR_CLASSES};InitCommonControlsEx(&ic);
    SetCurrentProcessExplicitAppUserModelID(APP_ID);
    keys=LoadAccelerators(instance,MAKEINTRESOURCE(ID_KEYS));
    if(!keys)return -1;
    reborn=RegisterWindowMessage(L"TaskbarCreated");
    taskbarCreated=RegisterWindowMessage(L"TaskbarButtonCreated");
    palette();
    WNDCLASSEX wc={sizeof(wc)};
    wc.hInstance=instance;wc.lpfnWndProc=proc;wc.hCursor=LoadCursor(NULL,IDC_ARROW);
    wc.hIcon=LoadIcon(instance,MAKEINTRESOURCE(101));wc.lpszClassName=L"OpenASHA.Native.Window";
    if(!RegisterClassEx(&wc))return -1;
    if(!initPage(&mainPage,608,514,WS_OVERLAPPEDWINDOW,WS_EX_APPWINDOW))return -1;
    if(!initPage(&quick,386,362,WS_POPUP,WS_EX_TOOLWINDOW|WS_EX_TOPMOST))return -1;
    styleBar(mainPage.hwnd);
    if(!oa_web_start(mainPage.hwnd,quick.hwnd,html,bytes)){
        oa_web_stop();
        MessageBox(NULL,L"OpenASHA could not load its interface. Check Microsoft Edge WebView2 Runtime.",L"OpenASHA",MB_ICONERROR);
        return -1;
    }
    tray.cbSize=sizeof(tray);tray.hWnd=mainPage.hwnd;tray.uID=1;
    tray.uFlags=NIF_ICON|NIF_MESSAGE|NIF_TIP|NIF_SHOWTIP;tray.uCallbackMessage=TRAY;
    SetTimer(mainPage.hwnd,1,45,NULL);
    return 1;
}
void oa_display(int mode){
    if(mode==1)showMain();
    else if(mode==0)ShowWindow(mainPage.hwnd,registered?SW_HIDE:SW_MINIMIZE);
    else if(mode==3)showQuick();
    else ShowWindow(quick.hwnd,SW_HIDE);
}
void oa_destroy(void){
    KillTimer(mainPage.hwnd,1);
    oa_web_stop();
    if(registered)Shell_NotifyIcon(NIM_DELETE,&tray);
    releaseTaskbar();releaseIcons();
    if(tray.hIcon)DestroyIcon(tray.hIcon);
    DestroyWindow(quick.hwnd);DestroyWindow(mainPage.hwnd);
    if(barBrush)DeleteObject(barBrush);
    if(barFont)DeleteObject(barFont);
    CloseHandle(singleton);
}
int oa_confirm(LPCWSTR title,LPCWSTR text){
    modal=TRUE;
    int answer=MessageBox(mainPage.hwnd,text,title,MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2);
    modal=FALSE;return answer==IDYES;
}
static void gamepad(void){
    static WORD previous;static ULONGLONG next;
    if(modal||GetForegroundWindow()!=mainPage.hwnd||GetTickCount64()<next)return;
    XINPUT_STATE state;
    if(XInputGetState(0,&state)!=ERROR_SUCCESS){next=GetTickCount64()+2000;return;}
    WORD buttons=state.Gamepad.wButtons,now=buttons&~previous;previous=buttons;
    if(!now)return;
    if(now & XINPUT_GAMEPAD_B)PostMessage(mainPage.hwnd,CLICK,ESCAPE,0);
    else oa_web_action(now);
}
int oa_wait(int *value){
    MSG m;
    while(GetMessage(&m,NULL,0,0)>0){
        if(m.message==CLICK){*value=(int)m.lParam;return (int)m.wParam;}
        if(m.message==WM_TIMER&&m.hwnd==mainPage.hwnd){checkTray();gamepad();return TICK;}
        HWND active=GetForegroundWindow();
        if(active==mainPage.hwnd||active==quick.hwnd){
            if(active==mainPage.hwnd && TranslateAccelerator(mainPage.hwnd,keys,&m))continue;
        }
        TranslateMessage(&m);DispatchMessage(&m);
    }
    return EXIT_APP;
}
// Use a separate shortcut so the native preview can never replace stable startup.
static HRESULT shortcut(int set,int *mode){
    WCHAR path[MAX_PATH],exe[MAX_PATH],arg[MAX_PATH],target[MAX_PATH];
    if(FAILED(SHGetFolderPath(NULL,CSIDL_STARTUP,NULL,SHGFP_TYPE_CURRENT,path)))return E_FAIL;
    if(FAILED(StringCchCat(path,MAX_PATH,L"\\OpenASHA Native.lnk"))||!GetModuleFileName(NULL,exe,MAX_PATH))return E_FAIL;
    DWORD attr=GetFileAttributes(path);BOOL exists=attr!=INVALID_FILE_ATTRIBUTES;
    if(exists && (attr&FILE_ATTRIBUTE_REPARSE_POINT))return E_ACCESSDENIED;
    IShellLinkW *link=NULL;IPersistFile *file=NULL;
    HRESULT hr=CoCreateInstance(&CLSID_ShellLink,NULL,CLSCTX_INPROC_SERVER,&IID_IShellLinkW,(void**)&link);
    if(FAILED(hr))return hr;
    hr=IShellLinkW_QueryInterface(link,&IID_IPersistFile,(void**)&file);if(FAILED(hr))goto end;
    if(exists){
        hr=IPersistFile_Load(file,path,STGM_READ);if(FAILED(hr))goto end;
        hr=IShellLinkW_GetPath(link,target,MAX_PATH,NULL,SLGP_RAWPATH);if(FAILED(hr))goto end;
        hr=IShellLinkW_GetArguments(link,arg,MAX_PATH);if(FAILED(hr))goto end;
        if(_wcsicmp(exe,target)||(arg[0]&&wcscmp(arg,L"--tray"))){hr=E_ACCESSDENIED;goto end;}
    }
    if(!set){*mode=exists?(arg[0]?2:1):0;goto end;}
    if(!*mode){if(exists&&!DeleteFile(path))hr=HRESULT_FROM_WIN32(GetLastError());goto end;}
    hr=IShellLinkW_SetPath(link,exe);if(FAILED(hr))goto end;
    hr=IShellLinkW_SetArguments(link,*mode==2?L"--tray":L"");if(FAILED(hr))goto end;
    hr=stampShortcut(link);if(FAILED(hr))goto end;
    hr=IPersistFile_Save(file,path,TRUE);
end:
    if(file)IPersistFile_Release(file);IShellLinkW_Release(link);return hr;
}
int oa_startup(int mode){int out=mode;return FAILED(shortcut(mode>=0,&out))?-1:out;}
void oa_settings(int item){
    LPCWSTR pages[]={L"ms-settings:sound",L"ms-settings:apps-volume",L"ms-settings:startupapps",L"ms-settings:taskbar"};
    if(item>=0 && item<4)ShellExecute(mainPage.hwnd,L"open",pages[item],NULL,NULL,SW_SHOWNORMAL);
}
int oa_protect(int protect,BYTE *data,DWORD size,BYTE *output,DWORD capacity){
    DATA_BLOB in={size,data},out={0};
    BOOL ok=protect?CryptProtectData(&in,NULL,NULL,NULL,NULL,CRYPTPROTECT_UI_FORBIDDEN,&out)
                   :CryptUnprotectData(&in,NULL,NULL,NULL,NULL,CRYPTPROTECT_UI_FORBIDDEN,&out);
    if(!ok)return 0;
    int n=out.cbData<=capacity?(int)out.cbData:0;
    if(n)CopyMemory(output,out.pbData,n);
    SecureZeroMemory(out.pbData,out.cbData);LocalFree(out.pbData);return n;
}
