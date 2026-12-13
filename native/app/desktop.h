// SPDX-License-Identifier: MIT
// Explorer integration for the native preview. The UI thread owns all shell
// objects. Commands always go back through the Rust application's event loop.
#define APP_ID L"OpenASHA.Project.Native"
// Keep the actual HMENU, its submenus, keyboard navigation and MSAA names.
// Win32 draws a light non-client menu strip even when the DWM caption is dark.
#include <oleacc.h>
typedef struct {
    MSAAMENUINFO accessible;
    WCHAR caption[128],label[128];
    WCHAR *shortcut;
    BOOL popup;
} MenuHeading;
static MenuHeading headings[6];
static HBRUSH barBrush;
static HFONT barFont;
// Only one level of command menus is used. Keep their labels in the native
// menu as well as in the accessibility record. Windows owns command routing.
static MenuHeading commands[16];
static HMENU openPopup;
static BOOL menuTracking;
static void popupStyle(HMENU menu,BOOL opening){
    if(opening && (!barBrush || openPopup || GetMenuItemCount(menu)>(int)ARRAYSIZE(commands)))return;
    if(!opening && openPopup!=menu)return;
    int count=GetMenuItemCount(menu);
    if(count<1)return;
    MENUINFO bg={sizeof(bg),MIM_BACKGROUND};
    bg.hbrBack=opening?barBrush:GetSysColorBrush(COLOR_MENU);
    if(opening && !SetMenuInfo(menu,&bg))return;
    openPopup=opening?menu:NULL;
    for(int pos=0;pos<count && pos<(int)ARRAYSIZE(commands);pos++){
        MenuHeading *h=commands+pos;
        MENUITEMINFO mi={sizeof(mi),MIIM_FTYPE|MIIM_DATA};
        if(!GetMenuItemInfo(menu,pos,TRUE,&mi))continue;
        if(opening){
            ZeroMemory(h,sizeof(*h));
            if(mi.fType&MFT_SEPARATOR)continue;
            if(!GetMenuString(menu,pos,h->caption,ARRAYSIZE(h->caption),MF_BYPOSITION))continue;
            h->popup=TRUE;
            StringCchCopy(h->label,ARRAYSIZE(h->label),h->caption);
            WCHAR *key=wcschr(h->label,L'\t');
            if(key){*key++=0;h->shortcut=key;}
            h->accessible.dwMSAASignature=MSAA_MENU_SIG;
            h->accessible.pszWText=h->caption+(h->caption[0]==L'&');
            h->accessible.cchWText=lstrlen(h->accessible.pszWText);
            mi.fType|=MFT_OWNERDRAW;mi.dwItemData=(ULONG_PTR)h;
        }else if(mi.dwItemData==(ULONG_PTR)h){
            mi.fType&=~MFT_OWNERDRAW;mi.dwItemData=0;
            mi.fMask|=MIIM_STRING;mi.dwTypeData=h->caption;
        }else continue;
        SetMenuItemInfo(menu,pos,TRUE,&mi);
    }
    if(!opening)SetMenuInfo(menu,&bg);
}
static void styleBar(HWND hwnd){
    HMENU bar=GetMenu(hwnd);if(!bar)return;
    NONCLIENTMETRICS m={sizeof(m)};
    if(!SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS,sizeof(m),&m,0,mainPage.dpi))return;
    HFONT font=CreateFontIndirect(&m.lfMenuFont);
    if(!font)return;
    if(barFont)DeleteObject(barFont);
    barFont=font;
    HBRUSH brush=dark?CreateSolidBrush(colors[BG]):NULL;
    MENUINFO info={sizeof(info),MIM_BACKGROUND};
    info.hbrBack=brush?brush:GetSysColorBrush(COLOR_MENUBAR);
    if(!SetMenuInfo(bar,&info)){if(brush)DeleteObject(brush);return;}
    if(barBrush)DeleteObject(barBrush);barBrush=brush;
    for(UINT n=0;n<ARRAYSIZE(headings);n++){
        MenuHeading *h=&headings[n];
        if(!*h->caption && !GetMenuString(bar,n,h->caption,ARRAYSIZE(h->caption),MF_BYPOSITION))continue;
        h->accessible.dwMSAASignature=MSAA_MENU_SIG;
        h->accessible.pszWText=h->caption+(h->caption[0]==L'&');
        h->accessible.cchWText=lstrlen(h->accessible.pszWText);
        MENUITEMINFO mi={sizeof(mi),MIIM_FTYPE|MIIM_DATA};
        mi.fType=brush?MFT_OWNERDRAW:MFT_STRING;
        mi.dwItemData=brush?(ULONG_PTR)h:0;
        SetMenuItemInfo(bar,n,TRUE,&mi);
    }
    DrawMenuBar(hwnd);
}
static BOOL measureHeading(MEASUREITEMSTRUCT *m){
    MenuHeading *h=(MenuHeading*)m->itemData;
    if(!h||!barFont)return FALSE;
    HDC dc=GetDC(mainPage.hwnd);HFONT old=SelectObject(dc,barFont);SIZE size={0};
    GetTextExtentPoint32(dc,h->accessible.pszWText,h->accessible.cchWText,&size);
    SelectObject(dc,old);ReleaseDC(mainPage.hwnd,dc);
    m->itemWidth=size.cx+scaled(&mainPage,h->popup?54:6);
    m->itemHeight=size.cy+scaled(&mainPage,h->popup?12:8);
    return TRUE;
}
static BOOL paintHeading(DRAWITEMSTRUCT *d){
    MenuHeading *h=(MenuHeading*)d->itemData;
    if(!h || !barFont)return FALSE;
    int saved=SaveDC(d->hDC);
    int back=(d->itemState&(ODS_HOTLIGHT|ODS_SELECTED))?LINE:BG;
    box(d->hDC,d->rcItem,0,back,back);
    SetBkMode(d->hDC,TRANSPARENT);SetTextColor(d->hDC,colors[TEXT]);SelectObject(d->hDC,barFont);
    UINT flags=DT_SINGLELINE|DT_VCENTER;
    if(d->itemState&ODS_NOACCEL)flags|=DT_HIDEPREFIX;
    if(h->popup){
        RECT r=d->rcItem;
        r.left+=scaled(&mainPage,29);r.right-=scaled(&mainPage,16);
        if(d->itemState&ODS_CHECKED){
            RECT tick=d->rcItem;tick.right=r.left;
            textout(&mainPage,d->hDC,tick,5,BRAND,DT_SINGLELINE|DT_CENTER|DT_VCENTER,L"\xe73e");
        }
        BOOL disabled=(d->itemState&(ODS_DISABLED|ODS_GRAYED))!=0;
        SetTextColor(d->hDC,disabled?RGB(142,142,142):colors[TEXT]);
        DrawText(d->hDC,h->label,-1,&r,flags|DT_LEFT);
        if(h->shortcut){
            if(!disabled)SetTextColor(d->hDC,colors[MUTED]);
            DrawText(d->hDC,h->shortcut,-1,&r,flags|DT_RIGHT);
        }
    }else DrawText(d->hDC,h->caption,-1,&d->rcItem,flags|DT_CENTER);
    RestoreDC(d->hDC,saved);return TRUE;
}
static HACCEL keys;
static int selectedTab;
static BOOL canImport;
enum { CAN_ACT=1, BUSY=2, MUTED_AUDIO=4, CAN_SWITCH=8, PHONE_ACTIVE=16,
       STARTING=32, NEEDS_PAIR=64, LOW_POWER=128, PHONE_BLOCKED=512 };
static void showQuick(void);
static UINT taskbarCreated;
static ITaskbarList3 *taskbar;
static BOOL registered, version4, buttonsAdded, overlaySet;
static int stateFlags;
static WCHAR primary[48];
static ULONGLONG nextRetry;
static HICON overlays[6], actions[6];

static COLORREF lampColor(int lamp){
    if(highContrast)return GetSysColor(COLOR_HIGHLIGHT);
    switch(lamp){
    case OK:return RGB(0,130,76);
    case WARN:return RGB(196,101,0);
    case BAD:return RGB(197,36,49);
    case BRAND:return RGB(0,96,191);
    default:return RGB(90,103,119);
    }
}
// Paint into an alpha DIB. GDI primitives on a compatible bitmap can leave
// transparent pixels where a status mark is meant to be visible.
static HICON shellIcon(int lamp,BOOL base,WCHAR symbol){
    const int side=32;
    BITMAPINFO info={0};
    info.bmiHeader.biSize=sizeof(BITMAPINFOHEADER);
    info.bmiHeader.biWidth=side;info.bmiHeader.biHeight=-side;
    info.bmiHeader.biPlanes=1;info.bmiHeader.biBitCount=32;
    DWORD *bits=NULL;
    HDC dc=CreateCompatibleDC(NULL);
    HBITMAP color=CreateDIBSection(dc,&info,DIB_RGB_COLORS,(void**)&bits,NULL,0);
    DWORD maskbits[32]={0};
    HBITMAP mask=CreateBitmap(side,side,1,1,maskbits);
    HICON result=NULL;
    if(dc && color && bits && mask){
        HBITMAP old=SelectObject(dc,color);
        ZeroMemory(bits,side*side*sizeof(*bits));
        if(base){
            DrawIconEx(dc,0,0,LoadIcon(instance,MAKEINTRESOURCE(101)),side,side,0,NULL,DI_NORMAL);
        }else{
            HFONT font=CreateFont(-21,0,0,0,FW_NORMAL,FALSE,FALSE,FALSE,DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,CLIP_DEFAULT_PRECIS,ANTIALIASED_QUALITY,DEFAULT_PITCH,L"Segoe Fluent Icons");
            HFONT previous=SelectObject(dc,font);
            SetTextColor(dc,RGB(255,255,255));SetBkMode(dc,TRANSPARENT);
            RECT r={0,0,side,side};
            DrawText(dc,&symbol,1,&r,DT_SINGLELINE|DT_CENTER|DT_VCENTER|DT_NOPREFIX);
            SelectObject(dc,previous);DeleteObject(font);
        }
        SelectObject(dc,old);GdiFlush();
        COLORREF bg=lampColor(lamp),fg=highContrast?GetSysColor(COLOR_HIGHLIGHTTEXT):RGB(255,255,255);
        for(int y=0;y<side;y++)for(int x=0;x<side;x++){
            DWORD *pixel=bits+y*side+x;
            int red=(int)((*pixel>>16)&255),a=*pixel>>24;
            if(base){
                if(!a)continue;
                red=min(255,max(0,(red*255/a-42)*255/213));
            }else{
                int dx=2*x-31,dy=2*y-31;
                a=min(255,max(0,(1024-dx*dx-dy*dy)*2));
            }
            DWORD rgba=(DWORD)a<<24;
            for(int n=0;n<3;n++){
                int shift=n*8;
                int v=(((bg>>shift)&255)*(255-red)+((fg>>shift)&255)*red)/255;
                rgba|=(DWORD)(v*a/255)<<(16-shift);
            }
            *pixel=rgba;
        }
        ICONINFO ii={TRUE,0,0,mask,color};result=CreateIconIndirect(&ii);
    }
    if(color)DeleteObject(color);if(mask)DeleteObject(mask);if(dc)DeleteDC(dc);
    return result;
}
static void releaseIcons(void){
    for(int i=0;i<6;i++){
        if(overlays[i])DestroyIcon(overlays[i]);
        if(actions[i])DestroyIcon(actions[i]);
        overlays[i]=actions[i]=NULL;
    }
}
static HICON badge(int lamp){
    static const WCHAR glyphs[]={0,0xe738,0xe717,0xe73e,0xe7ba,0xe711};
    if(!overlays[lamp])overlays[lamp]=shellIcon(lamp,FALSE,glyphs[lamp]);
    return overlays[lamp];
}
static HICON actionIcon(int i){
    static const WCHAR glyphs[]={0xe768,0xe71a,0xe74f,0xe767,0xe713,0xe710};
    if(!actions[i])actions[i]=shellIcon(i==1?BAD:BRAND,FALSE,glyphs[i]);
    return actions[i];
}
static void releaseTaskbar(void){
    if(taskbar)ITaskbarList3_Release(taskbar);
    taskbar=NULL;buttonsAdded=overlaySet=FALSE;
}
static void updateTaskbar(void){
    if(!taskbar||currentLamp<0)return;
    HWND hwnd=mainPage.hwnd;
    overlaySet=SUCCEEDED(ITaskbarList3_SetOverlayIcon(taskbar,hwnd,badge(currentLamp),tray.szTip));
    ITaskbarList3_SetThumbnailTooltip(taskbar,hwnd,tray.szTip);
    ITaskbarList3_SetProgressState(taskbar,hwnd,(stateFlags&STARTING)?TBPF_INDETERMINATE:TBPF_NOPROGRESS);
    THUMBBUTTON b[3]={0};
    const int ids[]={CMD_PRIMARY,CMD_MUTE,CMD_SETTINGS};
    const int icons[]={(stateFlags&BUSY)?1:(stateFlags&NEEDS_PAIR)?5:0,(stateFlags&MUTED_AUDIO)?3:2,4};
    LPCWSTR tips[]={primary,(stateFlags&MUTED_AUDIO)?L"Unmute hearing aids":L"Mute hearing aids",L"Settings"};
    for(int i=0;i<3;i++){
        b[i].dwMask=THB_ICON|THB_TOOLTIP|THB_FLAGS;b[i].iId=ids[i];
        b[i].hIcon=actionIcon(icons[i]);
        b[i].dwFlags=(i==0 && !(stateFlags&CAN_ACT))?THBF_DISABLED:(i==2?THBF_DISMISSONCLICK:THBF_ENABLED);
        StringCchCopy(b[i].szTip,ARRAYSIZE(b[i].szTip),tips[i]);
    }
    HRESULT hr=buttonsAdded?ITaskbarList3_ThumbBarUpdateButtons(taskbar,hwnd,3,b):
        ITaskbarList3_ThumbBarAddButtons(taskbar,hwnd,3,b);
    if(SUCCEEDED(hr))buttonsAdded=TRUE;
}
static void bindTaskbar(void){
    releaseTaskbar();
    if(SUCCEEDED(CoCreateInstance(&CLSID_TaskbarList,NULL,CLSCTX_INPROC_SERVER,&IID_ITaskbarList3,(void**)&taskbar))){
        if(FAILED(ITaskbarList3_HrInit(taskbar)))releaseTaskbar();
        else updateTaskbar();
    }
}
static BOOL iconRect(RECT *rect){
    NOTIFYICONIDENTIFIER id={sizeof(id),mainPage.hwnd,1};
    return registered && SUCCEEDED(Shell_NotifyIconGetRect(&id,rect));
}
static void syncTray(void){
    if(!tray.hIcon)return;
    if(registered && Shell_NotifyIcon(NIM_MODIFY,&tray))return;
    // The preview can move between a portable directory and an MSI install.
    // Identify the single instance by its window and uID, independent of path.
    registered=Shell_NotifyIcon(NIM_ADD,&tray) || Shell_NotifyIcon(NIM_MODIFY,&tray);
    version4=FALSE;
    if(registered){
        tray.uVersion=NOTIFYICON_VERSION_4;
        version4=Shell_NotifyIcon(NIM_SETVERSION,&tray);
    }
    nextRetry=GetTickCount64()+3000;
}
static void checkTray(void){
    if(!registered && GetTickCount64()>=nextRetry){
        syncTray();
        if(registered)PostMessage(mainPage.hwnd,CLICK,REDRAW,0);
    }
}
int oa_desktop_state(void){
    return (registered?1:0)|(buttonsAdded?2:0)|(overlaySet?4:0);
}
void oa_status(int color,const WCHAR *message,int minimize,int flags,const WCHAR *command){
    hideMin=minimize;
    WCHAR tip[128]={0};StringCchCopyNW(tip,ARRAYSIZE(tip),message,127);
    if(IS_HIGH_SURROGATE(tip[126]))tip[126]=0;
    if(color==currentLamp && stateFlags==flags && !wcscmp(tray.szTip,tip) && !wcscmp(primary,command))return;
    HICON old=NULL;
    if(color!=currentLamp){
        old=tray.hIcon;tray.hIcon=shellIcon(color,TRUE,0);
        if(!tray.hIcon)tray.hIcon=CopyIcon(LoadIcon(instance,MAKEINTRESOURCE(101)));
    }
    currentLamp=color;stateFlags=flags;
    StringCchCopy(tray.szTip,ARRAYSIZE(tray.szTip),tip);
    StringCchCopy(primary,ARRAYSIZE(primary),command);
    syncTray();updateTaskbar();
    if(old)DestroyIcon(old);
}
static void desktopCommand(UINT id,int captured){
    if(!id || modal || (id==CMD_PRIMARY && !(captured&CAN_ACT)))return;
    // Capture the intent before the next worker tick changes the UI.
    PostMessage(mainPage.hwnd,CLICK,id,0x100|captured);
}
void oa_navigation(int tab,int imports){
    selectedTab=tab;canImport=imports;
}
static HWND editField(void){
    HWND ctrl=GetDlgItem(mainPage.hwnd,CMD_NAME);
    return ctrl && IsWindowEnabled(ctrl) && IsWindowVisible(ctrl)?ctrl:NULL;
}
static void enableItem(HMENU menu,UINT id,BOOL yes){
    EnableMenuItem(menu,id,MF_BYCOMMAND|(yes?MF_ENABLED:MF_GRAYED));
}
static void prepareMenu(HMENU menu){
    BOOL idle=!(stateFlags&BUSY),paired=!(stateFlags&NEEDS_PAIR);
    if(GetMenuState(menu,CMD_HOME,MF_BYCOMMAND)!= (UINT)-1)
        CheckMenuRadioItem(menu,CMD_HOME,CMD_SETS,selectedTab,MF_BYCOMMAND);
    enableItem(menu,CMD_NEW,idle);
    enableItem(menu,CMD_IMPORT,idle && canImport);
    enableItem(menu,CMD_RENAME,idle && paired);
    enableItem(menu,CMD_HIDE,registered);
    enableItem(menu,CMD_DETAIL,paired);
    if(GetMenuState(menu,CMD_PRIMARY,MF_BYCOMMAND)!=(UINT)-1){
        ModifyMenu(menu,CMD_PRIMARY,MF_BYCOMMAND|MF_STRING,CMD_PRIMARY,primary);
        ModifyMenu(menu,CMD_MUTE,MF_BYCOMMAND|MF_STRING,CMD_MUTE,
            (stateFlags&MUTED_AUDIO)?L"&Unmute hearing aids\tCtrl+M":L"&Mute hearing aids\tCtrl+M");
        ModifyMenu(menu,CMD_PHONE,MF_BYCOMMAND|MF_STRING,CMD_PHONE,
        (stateFlags&PHONE_BLOCKED)?L"&Use PC once...":(stateFlags&PHONE_ACTIVE)?L"&Resume on PC":L"&Release to phone");
        enableItem(menu,CMD_PRIMARY,stateFlags&CAN_ACT);
        enableItem(menu,CMD_PHONE,stateFlags&CAN_SWITCH);
        enableItem(menu,CMD_RETRY_PHONE,(stateFlags&PHONE_BLOCKED)&&(stateFlags&CAN_SWITCH));
    }
    if(GetMenuState(menu,CMD_UNDO,MF_BYCOMMAND)!=(UINT)-1){
        HWND edit=editField();
        DWORD begin=0,end=0;
        if(edit)SendMessage(edit,EM_GETSEL,(WPARAM)&begin,(LPARAM)&end);
        enableItem(menu,CMD_UNDO,edit && SendMessage(edit,EM_CANUNDO,0,0));
        enableItem(menu,CMD_CUT,begin!=end);
        enableItem(menu,CMD_COPY,begin!=end);
        enableItem(menu,CMD_DELETE,begin!=end);
        enableItem(menu,CMD_PASTE,edit && IsClipboardFormatAvailable(CF_UNICODETEXT));
        enableItem(menu,CMD_SELECT,edit && GetWindowTextLength(edit));
    }
}
static void menuAction(UINT id){
    if(id>=CMD_UNDO && id<=CMD_SELECT){
        HWND edit=editField();if(!edit)return;
        static const UINT messages[]={WM_UNDO,WM_CUT,WM_COPY,WM_PASTE,WM_CLEAR,EM_SETSEL};
        SetFocus(edit);SendMessage(edit,messages[id-CMD_UNDO],0,id==CMD_SELECT?-1:0);
    }else if(id==CMD_HIDE){
        if(registered)ShowWindow(mainPage.hwnd,SW_HIDE);
    }else if(id==CMD_GUIDE){
        WCHAR path[MAX_PATH];DWORD len=GetModuleFileName(NULL,path,MAX_PATH);
        WCHAR *last=len && len<MAX_PATH?wcsrchr(path,L'\\'):NULL;
        if(last)*++last=0;
        if(!last || FAILED(StringCchCat(path,MAX_PATH,L"README.txt")) ||
            GetFileAttributes(path)==INVALID_FILE_ATTRIBUTES ||
            (INT_PTR)ShellExecute(mainPage.hwnd,L"open",path,NULL,NULL,SW_SHOWNORMAL)<=32)
            MessageBox(mainPage.hwnd,L"Open README.txt in the OpenASHA Native folder.",L"User guide",MB_OK|MB_ICONINFORMATION);
    }else if(id==CMD_ABOUT){
        modal=TRUE;
        ShellAbout(mainPage.hwnd,L"OpenASHA Native",L"Version " APP_VERSION L"\nASHA playback for Windows 11\nMIT license  ·  See THIRD_PARTY.txt for credits.",
            LoadIcon(instance,MAKEINTRESOURCE(101)));
        modal=FALSE;
    }else if(id<100){
        desktopCommand(id,stateFlags);
    }
}
static POINT anchor(void){
    POINT pt;RECT r;
    if(iconRect(&r)){
        pt.x=(r.left+r.right)/2;pt.y=r.top;
    }else{
        GetCursorPos(&pt);
    }
    return pt;
}
static void showMenu(POINT pt,BOOL fromTray){
    if(modal)return;
    ShowWindow(quick.hwnd,SW_HIDE);
    HMENU menu=CreatePopupMenu();if(!menu)return;
    int captured=stateFlags;
    WCHAR status[128];StringCchCopy(status,ARRAYSIZE(status),tray.szTip);
    WCHAR *levels=wcschr(status,L'\n');
    if(levels)*levels++=0;
    AppendMenu(menu,MF_STRING,CMD_OPEN,status);
    if(levels && !(captured&NEEDS_PAIR))AppendMenu(menu,MF_STRING,CMD_DETAIL,levels);
    AppendMenu(menu,MF_SEPARATOR,0,NULL);
    AppendMenu(menu,MF_STRING,CMD_QUICK,L"&Quick controls");
    SetMenuDefaultItem(menu,CMD_QUICK,FALSE);
    AppendMenu(menu,(captured&CAN_ACT)?MF_STRING:MF_GRAYED,CMD_PRIMARY,primary);
    AppendMenu(menu,MF_STRING,CMD_MUTE,(captured&MUTED_AUDIO)?L"&Unmute hearing aids":L"&Mute hearing aids");
    if((captured&CAN_SWITCH)&&(captured&PHONE_BLOCKED))AppendMenu(menu,MF_STRING,CMD_RETRY_PHONE,L"&Retry iPhone");
    if(captured&CAN_SWITCH)AppendMenu(menu,MF_STRING,CMD_PHONE,(captured&PHONE_BLOCKED)?L"&Use PC once...":(captured&PHONE_ACTIVE)?L"&Resume on PC":L"&Release to phone");
    AppendMenu(menu,MF_SEPARATOR,0,NULL);
    AppendMenu(menu,MF_STRING,CMD_SETS,L"&Hearing aids");
    AppendMenu(menu,MF_STRING,CMD_IPHONE,L"&iPhone priority...");
    AppendMenu(menu,MF_STRING,CMD_SETTINGS,L"&Settings");
    AppendMenu(menu,MF_SEPARATOR,0,NULL);
    AppendMenu(menu,MF_STRING,EXIT_APP,L"E&xit OpenASHA");
    SetForegroundWindow(mainPage.hwnd);
    UINT id=TrackPopupMenuEx(menu,TPM_RETURNCMD|TPM_RIGHTBUTTON|TPM_WORKAREA|TPM_BOTTOMALIGN|
        (GetSystemMetrics(SM_MENUDROPALIGNMENT)?TPM_RIGHTALIGN:TPM_LEFTALIGN),pt.x,pt.y,mainPage.hwnd,NULL);
    popupStyle(menu,FALSE);DestroyMenu(menu);PostMessage(mainPage.hwnd,WM_NULL,0,0);
    if(id)desktopCommand(id,captured);
    else if(fromTray && registered)Shell_NotifyIcon(NIM_SETFOCUS,&tray);
}
static void trayEvent(WPARAM w,LPARAM l){
    if(modal)return;
    UINT event=version4?LOWORD(l):(UINT)l;
    if(version4 && HIWORD(l)!=tray.uID)return;
    if(event==NIN_KEYSELECT || (version4?event==NIN_SELECT:event==WM_LBUTTONUP)){
        showQuick();
    }else if(version4?event==WM_CONTEXTMENU:event==WM_RBUTTONUP){
        POINT pt=anchor();
        if(version4 && (LONG)w!=-1){pt.x=(short)LOWORD(w);pt.y=(short)HIWORD(w);}
        showMenu(pt,TRUE);
    }
}
static HRESULT stampShortcut(IShellLinkW *link){
    static const PROPERTYKEY appId={{0x9f4c2855,0x9f79,0x4b39,{0xa8,0xd0,0xe1,0xd4,0x2d,0xe1,0xd5,0xf3}},5};
    IPropertyStore *store=NULL;
    HRESULT hr=IShellLinkW_QueryInterface(link,&IID_IPropertyStore,(void**)&store);
    if(FAILED(hr))return hr;
    PROPVARIANT v={0};v.vt=VT_LPWSTR;v.pwszVal=APP_ID;
    hr=IPropertyStore_SetValue(store,&appId,&v);
    if(SUCCEEDED(hr))hr=IPropertyStore_Commit(store);
    IPropertyStore_Release(store);
    return hr;
}
