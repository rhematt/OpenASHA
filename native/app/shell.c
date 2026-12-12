// SPDX-License-Identifier: MIT
// Native window lifetime and accessibility. The Rust model owns navigation,
// state and the meaning of each command. No radio I/O runs on the UI thread.
#define UNICODE
#define _UNICODE
#define COBJMACROS
#define WIN32_LEAN_AND_MEAN
#define _WIN32_WINNT 0x0A00
#include <windows.h>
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
#include <wchar.h>

enum { LABEL, CARD, BUTTON, CHECK, SLIDE, NAMEBOX, BATTERY, METER, DOT, GLYPH };
enum { TEXT, MUTED, BRAND, OK, WARN, BAD, BG, PANEL, LINE, ONBRAND, SOFT, HOVER, ONWARN };
enum { CLICK=WM_APP+7, TRAY=WM_APP+8, ACTIVATE=WM_APP+9 };
enum { TICK=0, CLOSE_APP=1, EXIT_APP, ESCAPE, REDRAW, ENDING };
typedef struct {
    int id,kind,x,y,w,h,style,value,enabled;
    WCHAR text[520];
    HWND hwnd;
} Item;
typedef struct {
    HWND hwnd;
    int dpi,scroll,total,width,n,old,focus;
    HFONT fonts[7]; HBRUSH brush;
    Item controls[320];
} Page;
static Page mainPage, quick, *page;
static COLORREF colors[13];
static BOOL dark,highContrast,hideMin,modal;
static UINT reborn;
static NOTIFYICONDATAW tray;
static HINSTANCE instance;
static int currentLamp=-1;
static HANDLE singleton;
static int scaled(Page *p,int n){return MulDiv(n,p->dpi,96);}
static RECT bounds(Page *p,Item *i){
    RECT r={scaled(p,i->x),scaled(p,i->y-p->scroll),scaled(p,i->x+i->w),scaled(p,i->y+i->h-p->scroll)};
    return r;
}
static void palette(void){
    DWORD light=1,sz=sizeof(light);
    HIGHCONTRASTW h={sizeof(h)};
    SystemParametersInfo(SPI_GETHIGHCONTRAST,sizeof(h),&h,0);
    highContrast=(h.dwFlags&HCF_HIGHCONTRASTON)!=0;
    RegGetValue(HKEY_CURRENT_USER,L"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",L"AppsUseLightTheme",RRF_RT_REG_DWORD,NULL,&light,&sz);
    dark=!light && !highContrast;
    const COLORREF lightColors[]={RGB(24,35,50),RGB(76,94,111),RGB(0,99,170),RGB(13,123,80),RGB(148,83,0),RGB(177,41,49),
        RGB(242,246,250),RGB(255,255,255),RGB(209,220,230),RGB(255,255,255),RGB(226,240,254),RGB(235,242,249),RGB(255,255,255)};
    const COLORREF darkColors[]={RGB(247,249,252),RGB(177,194,210),RGB(110,199,255),RGB(101,218,166),RGB(255,195,93),RGB(255,142,142),
        RGB(24,29,37),RGB(35,42,53),RGB(61,73,88),RGB(9,39,58),RGB(30,59,78),RGB(45,55,68),RGB(45,14,17)};
    CopyMemory(colors,dark?darkColors:lightColors,sizeof(colors));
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
static void paint(Page *p){
    PAINTSTRUCT ps;
    HDC dest=BeginPaint(p->hwnd,&ps);
    RECT all; GetClientRect(p->hwnd,&all);
    HDC dc=CreateCompatibleDC(dest);
    HBITMAP bitmap=CreateCompatibleBitmap(dest,all.right,all.bottom),old=SelectObject(dc,bitmap);
    box(dc,all,0,BG,BG);
    for(int k=0;k<p->n;k++){
        Item *i=&p->controls[k];RECT r=bounds(p,i);
        if(r.bottom<0||r.top>all.bottom)continue;
        int unit=scaled(p,1),value=i->value;
        switch(i->kind){
        case CARD:box(dc,r,scaled(p,20),i->style,i->style==PANEL?LINE:i->style);break;
        case BATTERY:{
            int c=value<0?MUTED:value<=10?BAD:value<=20?WARN:OK;
            int gap=scaled(p,2);
            r.right-=scaled(p,4);
            RECT end={r.right+unit,r.top+scaled(p,5),r.right+scaled(p,4),r.bottom-scaled(p,5)};
            box(dc,end,unit,c,c);
            box(dc,r,scaled(p,6),PANEL,c); InflateRect(&r,-gap,-gap);
            int width=r.right-r.left;
            for(int j=0;j<10;j++){
                RECT b={r.left+j*width/10,r.top,r.left+(j+1)*width/10-unit,r.bottom};
                int fill=(j*10<value)?c:LINE;box(dc,b,0,fill,fill);
            }
        }break;
        case METER:
            box(dc,r,scaled(p,4),LINE,LINE);
            if(value>0){r.right=r.left+(r.right-r.left)*value/100;box(dc,r,scaled(p,4),BRAND,BRAND);}
            break;
        case DOT:box(dc,r,scaled(p,i->w),i->style,i->style);break;
        default:break;
        }
    }
    BitBlt(dest,0,0,all.right,all.bottom,dc,0,0,SRCCOPY);
    SelectObject(dc,old);DeleteObject(bitmap);DeleteDC(dc);DeleteDC(dest);EndPaint(p->hwnd,&ps);
}
static void owner(Page *p,DRAWITEMSTRUCT *d){
    Item *i=(Item *)GetWindowLongPtr(d->hwndItem,GWLP_USERDATA); if(!i)return;
    RECT r=d->rcItem;
    HDC dc=d->hDC;
    if(i->kind==LABEL||i->kind==GLYPH){
        int font=i->style%10,fg=(i->style/10)%10,back=i->style/100;
        box(dc,r,0,back,back);
        UINT mode=i->value==3?DT_WORDBREAK:DT_SINGLELINE|DT_VCENTER;
        if(i->value==1)mode|=DT_RIGHT;
        if(i->value==2)mode|=DT_CENTER;
        textout(p,dc,r,font,fg,mode,i->text);return;
    }
    BOOL hover=!!(d->itemState&ODS_HOTLIGHT),down=!!(d->itemState&ODS_SELECTED);
    BOOL active=i->enabled!=0;
    int bg=i->style==1?BRAND:i->style==2?SOFT:i->style==3?BAD:PANEL;
    int fg=i->style==1?ONBRAND:i->style==2?BRAND:i->style==3?ONWARN:TEXT;
    int border=i->style==0?LINE:bg;
    if(i->kind==CHECK){
        box(dc,r,0,PANEL,PANEL);
        int a=scaled(p,20),y=(r.bottom-a)/2;
        RECT square={0,y,a,y+a};
        int fill=i->value?(active?BRAND:MUTED):PANEL;
        box(dc,square,scaled(p,6),fill,i->value?fill:MUTED);
        if(i->value)textout(p,dc,square,5,ONBRAND,DT_SINGLELINE|DT_CENTER|DT_VCENTER,L"\xE73E");
        r.left+=scaled(p,30);textout(p,dc,r,0,active?TEXT:MUTED,DT_SINGLELINE|DT_VCENTER,i->text);
    }else{
        int back=i->value?PANEL:BG;box(dc,r,0,back,back);
        if(!active){bg=BG;fg=MUTED;border=LINE;}
        else if((down||hover) && i->style==0){bg=HOVER;border=BRAND;}
        else if(down){border=TEXT;OffsetRect(&r,0,1);}
        box(dc,r,scaled(p,12),bg,border);
        InflateRect(&r,-scaled(p,6),0);
        int font=i->style==1||i->style==2?2:0;
        const WCHAR *icon=NULL;
        switch(i->id){
        case 10:if(i->y==18)icon=L"\xe767";break;
        case 11:if(i->y==18)icon=L"\xf270";break;
        case 12:if(i->y==18)icon=L"\xe713";break;
        case 16:icon=i->text[0]==L'M'?L"\xe74f":NULL;break;
        case 21:icon=L"\xe710";break;
        case 36:icon=L"\xe90f";break;
        case 35:icon=L"\xe8ea";break;
        case 25:icon=L"\xe8c8";break;
        }
        if(icon){
            SIZE size={0};HFONT old=SelectObject(dc,p->fonts[font]);
            GetTextExtentPoint32(dc,i->text,lstrlen(i->text),&size);
            SelectObject(dc,old);
            int step=scaled(p,25);
            if(size.cx+step<r.right-r.left){
                RECT a=r;a.left+=(r.right-r.left-size.cx-step)/2;a.right=a.left+scaled(p,18);
                textout(p,dc,a,5,fg,DT_SINGLELINE|DT_CENTER|DT_VCENTER,icon);
                r.left+=step;
            }
        }
        textout(p,dc,r,font,fg,DT_SINGLELINE|DT_CENTER|DT_VCENTER,i->text);
    }
    if((d->itemState&ODS_FOCUS) && !(d->itemState&ODS_NOFOCUSRECT)){r=d->rcItem;InflateRect(&r,-3,-3);DrawFocusRect(dc,&r);}
}
// Keep the native STATIC and checkbox roles and state for UI Automation.
// Only override painting. Focus, keyboard, mouse and check state stay native.
static LRESULT CALLBACK skin(HWND hwnd,UINT msg,WPARAM w,LPARAM l,UINT_PTR id,DWORD_PTR context){
    if(msg==WM_PAINT || msg==WM_PRINTCLIENT){
        PAINTSTRUCT ps; DRAWITEMSTRUCT draw={0};
        draw.hwndItem=hwnd;draw.hDC=msg==WM_PAINT?BeginPaint(hwnd,&ps):(HDC)w;
        if(GetFocus()==hwnd)draw.itemState|=ODS_FOCUS;
        GetClientRect(hwnd,&draw.rcItem);
        owner((Page*)context,&draw);
        if(msg==WM_PAINT)EndPaint(hwnd,&ps);
        return 0;
    }
    if(msg==WM_ERASEBKGND)return 1;
    if(msg==WM_NCDESTROY)RemoveWindowSubclass(hwnd,skin,id);
    return DefSubclassProc(hwnd,msg,w,l);
}
static void showMain(void){
    ShowWindow(quick.hwnd,SW_HIDE);
    ShowWindow(mainPage.hwnd,IsIconic(mainPage.hwnd)?SW_RESTORE:SW_SHOW);
    SetForegroundWindow(mainPage.hwnd);
}
static void showQuick(void){
    if(IsWindowVisible(quick.hwnd)){ ShowWindow(quick.hwnd,SW_HIDE);return; }
    POINT pos; GetCursorPos(&pos);
    MONITORINFO mon={sizeof(mon)};GetMonitorInfo(MonitorFromPoint(pos,MONITOR_DEFAULTTONEAREST),&mon);
    RECT a=mon.rcWork;
    int w=scaled(&quick,368),h=scaled(&quick,quick.total);
    int x=max(a.left,min(a.right-w-10,pos.x-w/2)),y=max(a.top,min(a.bottom-h-10,pos.y-h-8));
    SetWindowPos(quick.hwnd,HWND_TOPMOST,x,y,w,h,SWP_SHOWWINDOW);
    SetForegroundWindow(quick.hwnd);
}
static void reposition(Page *p){
    RECT client; GetClientRect(p->hwnd,&client);
    if(p==&mainPage){
        int height=MulDiv(client.bottom,96,p->dpi);
        p->scroll=min(max(p->scroll,0),max(0,p->total-height));
        SCROLLINFO si={sizeof(si),SIF_PAGE|SIF_RANGE|SIF_POS,0,p->total-1,(UINT)height,p->scroll,0};
        SetScrollInfo(p->hwnd,SB_VERT,&si,TRUE);
    }
    for(int k=0;k<p->n;k++){
        Item *i=&p->controls[k];if(!i->hwnd)continue;
        RECT r=bounds(p,i);
        SetWindowPos(i->hwnd,NULL,r.left,r.top,r.right-r.left,r.bottom-r.top,SWP_NOZORDER|SWP_NOACTIVATE|SWP_SHOWWINDOW);
    }
    InvalidateRect(p->hwnd,NULL,FALSE);
}
static void ensureFocus(Page *p){
    HWND child=GetFocus();if(!child||GetParent(child)!=p->hwnd)return;
    Item *i=(Item*)GetWindowLongPtr(child,GWLP_USERDATA);
    RECT r;GetClientRect(p->hwnd,&r);int height=MulDiv(r.bottom,96,p->dpi);
    if(!i)return;
    if(i->y<p->scroll){p->scroll=i->y-8;reposition(p);}
    else if(i->y+i->h>p->scroll+height){p->scroll=i->y+i->h-height+8;reposition(p);}
}
static LRESULT CALLBACK proc(HWND hwnd,UINT msg,WPARAM w,LPARAM l){
    Page *p=(Page*)GetWindowLongPtr(hwnd,GWLP_USERDATA);
    if(msg==WM_NCCREATE){p=((CREATESTRUCT*)l)->lpCreateParams;p->hwnd=hwnd;SetWindowLongPtr(hwnd,GWLP_USERDATA,(LONG_PTR)p);}
    if(!p)return DefWindowProc(hwnd,msg,w,l);
    if(reborn && msg==reborn){Shell_NotifyIcon(NIM_ADD,&tray);return 0;}
    switch(msg){
    case WM_DRAWITEM: owner(p,(DRAWITEMSTRUCT*)l);return TRUE;
    case WM_PAINT:paint(p);return 0;
    case WM_ERASEBKGND:return 1;
    case WM_CTLCOLORSTATIC:case WM_CTLCOLOREDIT:{
        SetBkColor((HDC)w,colors[PANEL]);SetTextColor((HDC)w,colors[TEXT]);return (LRESULT)p->brush;
    }
    case WM_SETTINGCHANGE:case WM_THEMECHANGED:case WM_SYSCOLORCHANGE:
        if(p->dpi){palette();fonts(p);PostMessage(hwnd,CLICK,REDRAW,0);}
        break;
    case WM_DPICHANGED:{
        RECT *r=(RECT*)l;p->dpi=HIWORD(w);fonts(p);
        SetWindowPos(hwnd,NULL,r->left,r->top,r->right-r->left,r->bottom-r->top,SWP_NOZORDER|SWP_NOACTIVATE);
        PostMessage(hwnd,CLICK,REDRAW,0);break;
    }
    case WM_ACTIVATE:
        if(p==&quick&&LOWORD(w)==WA_INACTIVE)ShowWindow(hwnd,SW_HIDE);
        break;
    case WM_SIZE:
        if(w==SIZE_MINIMIZED && p==&mainPage&&hideMin)ShowWindow(hwnd,SW_HIDE);
        else if(w!=SIZE_MINIMIZED&&p->dpi)PostMessage(hwnd,CLICK,REDRAW,0);
        break;
    case WM_MOUSEWHEEL:if(p==&mainPage){p->scroll-=GET_WHEEL_DELTA_WPARAM(w)/WHEEL_DELTA*52;reposition(p);}return 0;
    case WM_VSCROLL:if(p==&mainPage){
        switch(LOWORD(w)){
        case SB_THUMBTRACK:case SB_THUMBPOSITION:p->scroll=HIWORD(w);break;
        case SB_LINEUP:p->scroll-=24;break;case SB_LINEDOWN:p->scroll+=24;break;
        case SB_PAGEUP:p->scroll-=220;break;case SB_PAGEDOWN:p->scroll+=220;break;
        }
        reposition(p);
    }return 0;
    case WM_HSCROLL:
        if(l)PostMessage(hwnd,CLICK,GetDlgCtrlID((HWND)l),SendMessage((HWND)l,TBM_GETPOS,0,0));return 0;
    case WM_COMMAND:if(HIWORD(w)==BN_CLICKED&&l){PostMessage(hwnd,CLICK,LOWORD(w),0);return 0;}break;
    case WM_CLOSE:if(p==&quick)ShowWindow(hwnd,SW_HIDE);else PostMessage(hwnd,CLICK,CLOSE_APP,0);return 0;
    case WM_QUERYENDSESSION:PostMessage(hwnd,CLICK,ENDING,0);return TRUE;
    case ACTIVATE:showMain();break;
    case TRAY:if(l==WM_LBUTTONUP||l==WM_RBUTTONUP||l==NIN_KEYSELECT)showQuick();break;
    }
    return DefWindowProc(hwnd,msg,w,l);
}
static HICON statusIcon(int c){
    int size=32;HDC desk=GetDC(NULL),dc=CreateCompatibleDC(desk);
    HBITMAP color=CreateCompatibleBitmap(desk,size,size),mask=CreateBitmap(size,size,1,1,NULL);
    HBITMAP old=SelectObject(dc,color);PatBlt(dc,0,0,size,size,BLACKNESS);
    HICON icon=LoadIcon(instance,MAKEINTRESOURCE(101));
    DrawIconEx(dc,0,0,icon,30,30,0,NULL,DI_NORMAL);
    RECT r={15,15,32,32};box(dc,r,17,c,BG);
    SelectObject(dc,mask);PatBlt(dc,0,0,size,size,WHITENESS);
    DrawIconEx(dc,0,0,icon,30,30,0,NULL,DI_MASK);
    SelectObject(dc,GetStockObject(BLACK_PEN));SelectObject(dc,GetStockObject(BLACK_BRUSH));
    Ellipse(dc,15,15,32,32);
    SelectObject(dc,old);
    ICONINFO ii={TRUE,0,0,mask,color};HICON result=CreateIconIndirect(&ii);
    DeleteObject(mask);DeleteObject(color);DeleteDC(dc);ReleaseDC(NULL,desk);
    return result;
}
void oa_status(int color,const WCHAR *message,int minimize){
    hideMin=minimize;
    if(color==currentLamp && !wcscmp(tray.szTip,message))return;
    BOOL first=currentLamp<0;currentLamp=color;
    HICON old=tray.hIcon;tray.hIcon=statusIcon(color);
    StringCchCopyNW(tray.szTip,128,message,127);
    Shell_NotifyIcon(first?NIM_ADD:NIM_MODIFY,&tray);
    if(old) DestroyIcon(old);
}
static BOOL initPage(Page *p,int width,int height,DWORD style,DWORD ex){
    p->dpi=GetDpiForSystem(); p->width=width;
    RECT client={0,0,scaled(p,width),scaled(p,height)},work;
    AdjustWindowRectExForDpi(&client,style,FALSE,ex,p->dpi);
    SystemParametersInfo(SPI_GETWORKAREA,0,&work,0);
    int w=client.right-client.left,h=min(work.bottom-work.top,client.bottom-client.top);
    HWND hwnd=CreateWindowEx(ex,L"OpenASHA.Native.Window",p==&quick?L"OpenASHA quick controls":L"OpenASHA  ·  Native preview",
        style|WS_CLIPCHILDREN,work.left+(work.right-work.left-w)/2,work.top+(work.bottom-work.top-h)/2,w,h,NULL,NULL,instance,p);
    if(!hwnd)return FALSE;
    p->dpi=GetDpiForWindow(hwnd);fonts(p);
    int round=2;DwmSetWindowAttribute(hwnd,33,&round,sizeof(round));
    return TRUE;
}
int oa_init(void){
    instance=GetModuleHandle(NULL);
    singleton=CreateMutex(NULL,FALSE,L"Local\\OpenASHA-Native-UI");
    if(!singleton)return -1;
    if(GetLastError()==ERROR_ALREADY_EXISTS){
        HWND other=FindWindow(L"OpenASHA.Native.Window",L"OpenASHA  ·  Native preview");
        if(other)PostMessage(other,ACTIVATE,0,0);
        return 0;
    }
    INITCOMMONCONTROLSEX ic={sizeof(ic),ICC_STANDARD_CLASSES|ICC_BAR_CLASSES};InitCommonControlsEx(&ic);
    palette();
    WNDCLASSEX wc={sizeof(wc)};
    wc.hInstance=instance;wc.lpfnWndProc=proc;wc.hCursor=LoadCursor(NULL,IDC_ARROW);
    wc.hIcon=LoadIcon(instance,MAKEINTRESOURCE(101));wc.lpszClassName=L"OpenASHA.Native.Window";
    if(!RegisterClassEx(&wc))return -1;
    if(!initPage(&mainPage,552,594,WS_CAPTION|WS_SYSMENU|WS_MINIMIZEBOX|WS_VSCROLL,WS_EX_APPWINDOW))return -1;
    if(!initPage(&quick,368,340,WS_POPUP,WS_EX_TOOLWINDOW|WS_EX_TOPMOST))return -1;
    reborn=RegisterWindowMessage(L"TaskbarCreated");
    tray.cbSize=sizeof(tray);tray.hWnd=mainPage.hwnd;tray.uID=1;
    tray.uFlags=NIF_ICON|NIF_MESSAGE|NIF_TIP;tray.uCallbackMessage=TRAY;
    SetTimer(mainPage.hwnd,1,45,NULL);
    return 1;
}
void oa_display(int mode){
    if(mode==1)showMain();
    else if(mode==0)ShowWindow(mainPage.hwnd,SW_HIDE);
    else ShowWindow(quick.hwnd,SW_HIDE);
}
void oa_destroy(void){
    Shell_NotifyIcon(NIM_DELETE,&tray);
    if(tray.hIcon)DestroyIcon(tray.hIcon);
    DestroyWindow(quick.hwnd);DestroyWindow(mainPage.hwnd);
    CloseHandle(singleton);
}
void oa_begin(int isquick,int reset){
    page=isquick?&quick:&mainPage;
    page->old=page->n;page->n=0;
    if(reset)page->scroll=0;
    page->focus=reset;
}
void oa_item(int id,int kind,int x,int y,int w,int h,int style,int value,int enabled,LPCWSTR text){
    Page *p=page;if(p->n>=320)return;
    int k=p->n++;
    Item *i=&p->controls[k];
    BOOL same=k<p->old && i->id==id && i->kind==kind;
    if(!same&&i->hwnd){DestroyWindow(i->hwnd);i->hwnd=NULL;}
    BOOL changed=!same || wcscmp(i->text,text)!=0 || i->style!=style || i->value!=value || i->enabled!=enabled;
    i->id=id;i->kind=kind;i->x=x;i->y=y;i->w=w;i->h=h;i->style=style;i->value=value;i->enabled=enabled;
    StringCchCopyNW(i->text,520,text,519);
    if(kind==CARD||kind==BATTERY||kind==METER||kind==DOT)return;
    if(!i->hwnd){
        LPCWSTR type=L"BUTTON";DWORD flags=WS_CHILD|WS_TABSTOP|BS_OWNERDRAW,ex=0;
        if(kind==NAMEBOX){type=L"EDIT";flags=WS_CHILD|WS_TABSTOP|ES_AUTOHSCROLL;ex=WS_EX_CLIENTEDGE;}
        if(kind==SLIDE){type=TRACKBAR_CLASS;flags=WS_CHILD|WS_TABSTOP|TBS_NOTICKS|TBS_TRANSPARENTBKGND;}
        if(kind==LABEL||kind==GLYPH){type=L"STATIC";flags=WS_CHILD|SS_LEFT|SS_NOPREFIX;}
        if(kind==CHECK)flags=WS_CHILD|WS_TABSTOP|BS_AUTOCHECKBOX;
        i->hwnd=CreateWindowEx(ex,type,text,flags,0,0,0,0,p->hwnd,(HMENU)(INT_PTR)id,instance,NULL);
        if(!i->hwnd)return;
        SetWindowLongPtr(i->hwnd,GWLP_USERDATA,(LONG_PTR)i);
        if(kind==LABEL||kind==GLYPH||kind==CHECK)SetWindowSubclass(i->hwnd,skin,1,(DWORD_PTR)p);
        if(kind==SLIDE)SendMessage(i->hwnd,TBM_SETRANGE,FALSE,MAKELPARAM(0,100));
        if(kind==NAMEBOX)SendMessage(i->hwnd,EM_SETLIMITTEXT,40,0);
    }else if(changed && kind!=NAMEBOX)SetWindowText(i->hwnd,text);
    if(kind==SLIDE && SendMessage(i->hwnd,TBM_GETPOS,0,0)!=value)SendMessage(i->hwnd,TBM_SETPOS,TRUE,value);
    if(kind==CHECK&&SendMessage(i->hwnd,BM_GETCHECK,0,0)!=(LRESULT)value)SendMessage(i->hwnd,BM_SETCHECK,value?BST_CHECKED:BST_UNCHECKED,0);
    if(kind==NAMEBOX||kind==SLIDE)SendMessage(i->hwnd,WM_SETFONT,(WPARAM)p->fonts[0],FALSE);
    if(IsWindowEnabled(i->hwnd)!=enabled)EnableWindow(i->hwnd,enabled);
    if(changed||p->focus)InvalidateRect(i->hwnd,NULL,FALSE);
}
void oa_end(int height){
    Page *p=page;p->total=height;
    for(int k=p->n;k<p->old;k++){
        Item *i=&p->controls[k];if(i->hwnd)DestroyWindow(i->hwnd);ZeroMemory(i,sizeof(Item));
    }
    reposition(p);
    if(p->focus&&GetForegroundWindow()==p->hwnd){
        HWND target=GetDlgItem(p->hwnd,p->focus);
        if(!target || !IsWindowEnabled(target))target=GetNextDlgTabItem(p->hwnd,NULL,FALSE);
        if(target)SetFocus(target);
    }
}
void oa_name(int id,WCHAR *out){GetDlgItemText(mainPage.hwnd,id,out,41);}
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
    HWND focus=GetFocus();
    if(now&(XINPUT_GAMEPAD_DPAD_UP|XINPUT_GAMEPAD_DPAD_DOWN)){
        SetFocus(GetNextDlgTabItem(mainPage.hwnd,focus,!!(now&XINPUT_GAMEPAD_DPAD_UP)));ensureFocus(&mainPage);
    }else if(now & XINPUT_GAMEPAD_B)PostMessage(mainPage.hwnd,CLICK,ESCAPE,0);
    else if(focus && GetParent(focus)==mainPage.hwnd){
        Item *i=(Item*)GetWindowLongPtr(focus,GWLP_USERDATA);
        if(i&&i->kind==SLIDE && (now&(XINPUT_GAMEPAD_DPAD_LEFT|XINPUT_GAMEPAD_DPAD_RIGHT)))
            PostMessage(mainPage.hwnd,CLICK,i->id,min(100,max(0,i->value+((now&XINPUT_GAMEPAD_DPAD_LEFT)?-2:2))));
        else if(i && (now&XINPUT_GAMEPAD_A) && (i->kind==BUTTON||i->kind==CHECK))SendMessage(focus,BM_CLICK,0,0);
    }
}
int oa_wait(int *value){
    MSG m;
    while(GetMessage(&m,NULL,0,0)>0){
        if(m.message==CLICK){*value=(int)m.lParam;return (int)m.wParam;}
        if(m.message==WM_TIMER&&m.hwnd==mainPage.hwnd){gamepad();return TICK;}
        HWND active=GetForegroundWindow();
        if(active==mainPage.hwnd||active==quick.hwnd){
            if(m.message==WM_KEYDOWN&&m.wParam==VK_ESCAPE){
                if(active==quick.hwnd){ShowWindow(quick.hwnd,SW_HIDE);continue;}
                return ESCAPE;
            }
            if(m.message==WM_KEYDOWN&&m.wParam==VK_RETURN){
                HWND ctrl=GetFocus();
                if(ctrl&&GetParent(ctrl)==active){
                    Item *i=(Item*)GetWindowLongPtr(ctrl,GWLP_USERDATA);
                    if(i && (i->kind==BUTTON||i->kind==CHECK)){SendMessage(ctrl,BM_CLICK,0,0);continue;}
                }
            }
            if(IsDialogMessage(active,&m)){ensureFocus(active==mainPage.hwnd?&mainPage:&quick);continue;}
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
    hr=IPersistFile_Save(file,path,TRUE);
end:
    if(file)IPersistFile_Release(file);IShellLinkW_Release(link);return hr;
}
int oa_startup(int mode){int out=mode;return FAILED(shortcut(mode>=0,&out))?-1:out;}
void oa_settings(int item){
    LPCWSTR pages[]={L"ms-settings:sound",L"ms-settings:apps-volume",L"ms-settings:startupapps"};
    if(item>=0 && item<3)ShellExecute(mainPage.hwnd,L"open",pages[item],NULL,NULL,SW_SHOWNORMAL);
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
