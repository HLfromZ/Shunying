#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include "local_time.h"
#include <shellapi.h>
#include <shlobj.h>
#include <shellscalingapi.h>
#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.Foundation.Collections.h>
#include <winrt/Windows.Globalization.h>
#include <winrt/Windows.Graphics.Imaging.h>
#include <winrt/Windows.Media.Ocr.h>
#include <winrt/Windows.Storage.Streams.h>
#include <cstring>
#include <string>
#include <algorithm>
#include <vector>
#pragma comment(lib,"shcore.lib")

struct Screen { uint32_t id; int32_t left,top; uint32_t w,h; float scale,range; };
struct Census {Screen *row; int n,max; POINT mouse;};
static BOOL CALLBACK visit(HMONITOR m,HDC,LPRECT box,LPARAM p){
    auto &list=*reinterpret_cast<Census*>(p);
    if(list.n==list.max) return FALSE;
    UINT dpi=96,tmp=96;GetDpiForMonitor(m,MDT_EFFECTIVE_DPI,&dpi,&tmp);
    list.row[list.n]={uint32_t(uintptr_t(m)),box->left,box->top,UINT(box->right-box->left),UINT(box->bottom-box->top),dpi/96.f,1.f};
    if(PtInRect(box,list.mouse))std::swap(list.row[list.n],list.row[0]);
    list.n++;return TRUE;
}
extern "C" int sy_screens(Screen *out,int limit){
    Census ctx{out,0,limit,{}};GetCursorPos(&ctx.mouse);
    EnumDisplayMonitors(nullptr,nullptr,visit,(LPARAM)&ctx);
    return ctx.n;
}
extern "C" void sy_init(){SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);}
extern "C" HWND sy_hwnd(const char *name){
    HWND h=nullptr;
    while((h=FindWindowExA(nullptr,h,nullptr,name))){
        DWORD pid=0;GetWindowThreadProcessId(h,&pid);
        if(pid==GetCurrentProcessId())return h;
    }
    return nullptr;
}
struct Board{
    HWND owner=CreateWindowExW(0,L"STATIC",L"",0,0,0,0,0,HWND_MESSAGE,nullptr,nullptr,nullptr);
    bool ready=owner&&OpenClipboard(owner)!=0;
    ~Board(){if(ready)CloseClipboard();if(owner)DestroyWindow(owner);}
};
// Allocate everything before opening the clipboard. Ownership transfers only
// after SetClipboardData succeeds.
struct Payload {
    HGLOBAL handle;
    Payload(const void *src,size_t n):handle(GlobalAlloc(GMEM_MOVEABLE,n)){
        if(!handle)return;
        if(auto ptr=GlobalLock(handle)){memcpy(ptr,src,n);GlobalUnlock(handle);}
        else{GlobalFree(handle);handle=nullptr;}
    }
    Payload(const Payload&)=delete;
    ~Payload(){if(handle)GlobalFree(handle);}
    bool publish(UINT id){
        if(!SetClipboardData(id,handle))return false;
        handle=nullptr;
        return true;
    }
};
extern "C" bool sy_copy(const char *path,const uint8_t* buf,size_t n){
    if(!path){
        int len=MultiByteToWideChar(CP_UTF8,0,(LPCSTR)buf,int(n),nullptr,0);
        std::wstring wide(len+1,0);MultiByteToWideChar(CP_UTF8,0,(LPCSTR)buf,int(n),wide.data(),len);
        Payload text(wide.data(),wide.size()*2);
        Board cb;return text.handle&&cb.ready&&EmptyClipboard()&&text.publish(CF_UNICODETEXT);
    }
    const int count=MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,path,-1,nullptr,0);
    if(!count)return false;
    // CF_HDROP contains a double-NUL-terminated list of UTF-16 paths.
    std::vector<uint8_t> drop(sizeof(DROPFILES)+(size_t(count)+1)*sizeof(wchar_t));
    auto header=reinterpret_cast<DROPFILES*>(drop.data());
    header->pFiles=sizeof(DROPFILES);
    header->fWide=TRUE;
    if(!MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,path,-1,reinterpret_cast<wchar_t*>(header+1),count))return false;
    Payload file(drop.data(),drop.size());
    if(!file.handle)return false;
    if(!n){
        Board cb;
        return cb.ready&&EmptyClipboard()&&file.publish(CF_HDROP);
    }
    UINT png=RegisterClipboardFormatW(L"PNG"),mime=RegisterClipboardFormatW(L"image/png");
    Payload data(buf,n),alias(buf,n);
    if(!png||!mime||!data.handle||!alias.handle)return false;
    Board cb;
    if(!cb.ready||!EmptyClipboard()||!file.publish(CF_HDROP))return false;
    // Once CF_HDROP is visible its file must stay alive even if an alias fails.
    bool native=data.publish(png);
    bool web=alias.publish(mime);
    if(native || web)return true;
    return !EmptyClipboard();
}
using Allocate=uint8_t*(*)(void*,size_t);
static size_t pasteFile(HDROP drop,void *context,Allocate allocate){
    if(!drop || DragQueryFileW(drop,0xffffffff,nullptr,0)!=1)return 0;
    UINT length=DragQueryFileW(drop,0,nullptr,0);
    if(length<3||length>32767)return 0;
    std::wstring path(length+1,0);
    if(DragQueryFileW(drop,0,path.data(),length+1)!=length)return 0;
    if(path[1]!=L':'||path[2]!=L'\\')return 0;
    const auto drive=GetDriveTypeW(path.substr(0,3).c_str());
    if(drive!=DRIVE_FIXED&&drive!=DRIVE_REMOVABLE)return 0;
    int n=WideCharToMultiByte(CP_UTF8,WC_ERR_INVALID_CHARS,path.data(),length,nullptr,0,nullptr,nullptr);
    if(!n)return 0;
    auto dst=allocate(context,n);
    return dst?WideCharToMultiByte(CP_UTF8,WC_ERR_INVALID_CHARS,path.data(),length,reinterpret_cast<char*>(dst),n,nullptr,nullptr):0;
}
extern "C" size_t sy_paste(void *context,Allocate allocate,bool *file){
    Board cb;if(!cb.ready)return 0;
    for(auto fmt:{L"PNG",L"image/png",L"JPEG",L"image/jpeg"}){
        auto obj=GetClipboardData(RegisterClipboardFormatW(fmt));
        if(!obj)continue;
        size_t n=GlobalSize(obj);
        if(!n)continue;
        auto mem=GlobalLock(obj);if(!mem)continue;
        auto dst=allocate(context,n);
        if(dst)memcpy(dst,mem,n);
        GlobalUnlock(obj);
        return dst?n:0;
    }
    if(auto n=pasteFile(static_cast<HDROP>(GetClipboardData(CF_HDROP)),context,allocate)){
        *file=true;
        return n;
    }
    auto bitmap=GetClipboardData(CF_DIB);
    if(!bitmap)return 0;
    auto len=GlobalSize(bitmap);
    if(len<sizeof(BITMAPINFOHEADER)||len>512u*1024u*1024u)return 0;
    size_t total=sizeof(BITMAPFILEHEADER)+len;
    auto data=static_cast<const BITMAPINFOHEADER*>(GlobalLock(bitmap));
    if(!data)return 0;
    BITMAPINFOHEADER info=*data;
    BITMAPFILEHEADER header{};
    header.bfType=0x4d42;header.bfSize=DWORD(total);
    const auto colors=info.biClrUsed? info.biClrUsed:(info.biBitCount<=8?1u<<info.biBitCount:0u);
    const size_t masks=(info.biCompression==BI_BITFIELDS&&info.biSize==40)?12:0;
    const size_t offset=sizeof(header)+size_t(info.biSize)+size_t(colors)*4+masks;
    if(offset>total||info.biSize<40){GlobalUnlock(bitmap);return 0;}
    header.bfOffBits=DWORD(offset);
    auto dst=allocate(context,total);
    if(dst){memcpy(dst,&header,sizeof(header));memcpy(dst+sizeof(header),data,len);}
    GlobalUnlock(bitmap);return dst?total:0;
}
extern "C" bool sy_ocr(const uint8_t* p,uint32_t w,uint32_t h,char *dst,size_t cap){
    try{
        using namespace winrt::Windows;
        using namespace Graphics::Imaging;
        winrt::init_apartment();
        struct Scope{~Scope(){winrt::uninit_apartment();}} scope;
        auto engine=Media::Ocr::OcrEngine::TryCreateFromUserProfileLanguages();
        if(!engine)return false;
        Storage::Streams::DataWriter writer;
        std::vector<uint8_t> gray(size_t(w)*h);
        for(auto &v:gray){v=uint8_t((p[0]*77+p[1]*150+p[2]*29)>>8);p+=4;}
        writer.WriteBytes(gray);
        auto img=SoftwareBitmap::CreateCopyFromBuffer(writer.DetachBuffer(),BitmapPixelFormat::Gray8,w,h);
        auto result=engine.RecognizeAsync(img).get();
        std::string text;
        for(auto const& line:result.Lines()){
            float x=float(w),y=float(h),right=0,bottom=0;
            for(auto const& word:line.Words()){
                auto box=word.BoundingRect();
                x=std::min(x,box.X);y=std::min(y,box.Y);right=std::max(right,box.X+box.Width);bottom=std::max(bottom,box.Y+box.Height);
            }
            if(right>x&&bottom>y)text+=std::to_string(x)+","+std::to_string(y)+","+std::to_string(right-x)+","+std::to_string(bottom-y)+"\t"+winrt::to_string(line.Text())+"\n";
        }
        if(text.length()>=cap)return false;
        memcpy(dst,text.c_str(),text.length()+1);return true;
    }catch(...){return false;}
}

#include <uiautomation.h>
#include <shobjidl.h>
#include <dwmapi.h>
#include <wrl/client.h>
#include <windowsx.h>
struct Target{int x,y,w,h;uint64_t handle;uint32_t pid;};
struct Stack{Target* items;int n,limit;bool includeApp;};
static BOOL CALLBACK addRoot(HWND w,LPARAM param){
 auto &v=*reinterpret_cast<Stack*>(param);DWORD proc;
 GetWindowThreadProcessId(w,&proc);
 if((!v.includeApp&&proc==GetCurrentProcessId())||!IsWindowVisible(w)||IsIconic(w))return TRUE;
 auto style=GetWindowLongPtrW(w,GWL_EXSTYLE);
 if((style&WS_EX_TRANSPARENT)||((style&WS_EX_NOACTIVATE)&&(style&WS_EX_NOREDIRECTIONBITMAP)))return TRUE;
 DWORD hidden=0;DwmGetWindowAttribute(w,DWMWA_CLOAKED,&hidden,sizeof(hidden));
 if(hidden)return TRUE;
 RECT r;
 if(FAILED(DwmGetWindowAttribute(w,DWMWA_EXTENDED_FRAME_BOUNDS,&r,sizeof(r)))&&!GetWindowRect(w,&r))return TRUE;
 if(r.right-r.left<14||r.bottom-r.top<14)return TRUE;
 v.items[v.n++]={int(r.left),int(r.top),int(r.right-r.left),int(r.bottom-r.top),uint64_t(w),proc};
 return v.n<v.limit;
}
extern "C" int sy_list(Target *out,int limit,bool includeApp){
 Stack v{out,0,limit,includeApp};EnumWindows(addRoot,LPARAM(&v));return v.n;
}
// Look below the frozen overlay, starting at the captured window. Native
// controls can be missing from the UI Automation control tree.
static HWND capturedWindow(Target target){
    HWND parent=reinterpret_cast<HWND>(target.handle);
    DWORD pid=0;
    return GetWindowThreadProcessId(parent,&pid) && pid==target.pid ? parent : nullptr;
}
extern "C" int sy_controls(Target target,int x,int y,Target *out,int limit){
    HWND parent=capturedWindow(target);
    if(!parent)return 0;
    const POINT screen{x,y};
    int count=0;
    while (count<limit) {
        POINT local=screen;
        if (!ScreenToClient(parent,&local)) break;
        HWND child=ChildWindowFromPointEx(parent,local,CWP_SKIPINVISIBLE|CWP_SKIPTRANSPARENT);
        if (!child || child==parent) break;
        RECT r;
        if (!GetWindowRect(child,&r) || !PtInRect(&r,screen)) break;
        out[count++]={int(r.left),int(r.top),int(r.right-r.left),int(r.bottom-r.top),target.handle,target.pid};
        parent=child;
    }
    return count;
}
extern "C" int sy_elements(Target target,int x,int y,Target *out,int limit){
 if(!capturedWindow(target))return 0;
 using Microsoft::WRL::ComPtr;
 HRESULT init=CoInitializeEx(nullptr,COINIT_MULTITHREADED);if(FAILED(init))return 0;
 struct Finish{~Finish(){CoUninitialize();}} finish;
 ComPtr<IUIAutomation> api;
 if(FAILED(CoCreateInstance(CLSID_CUIAutomation,nullptr,CLSCTX_INPROC_SERVER,IID_PPV_ARGS(&api))))return 0;
 ComPtr<IUIAutomation2> opts;
 if(SUCCEEDED(api.As(&opts))){opts->put_ConnectionTimeout(120);opts->put_TransactionTimeout(90);}
 ComPtr<IUIAutomationElement> root;
 if(FAILED(api->ElementFromHandle((HWND)target.handle,&root))||!root)return 0;
 ComPtr<IUIAutomationTreeWalker> walker;
 if(FAILED(api->get_ControlViewWalker(&walker))||!walker)return 0;
 int count=0,visited=0;auto start=GetTickCount64();
 for(int depth=0;root&&depth<16&&count<limit;depth++){
   ComPtr<IUIAutomationElement> it;walker->GetFirstChildElement(root.Get(),&it);
   root.Reset();
   while(it&&visited++<160&&GetTickCount64()-start<125){
     RECT r{};
     if(SUCCEEDED(it->get_CurrentBoundingRectangle(&r))&&PtInRect(&r,{x,y})){
       out[count++]={int(r.left),int(r.top),int(r.right-r.left),int(r.bottom-r.top),target.handle,target.pid};
       root=it;break;
     }
     ComPtr<IUIAutomationElement> next;
     walker->GetNextSiblingElement(it.Get(),&next);it=next;
   }
 }
 return count;
}
extern "C" int sy_modifiers(){return ((GetAsyncKeyState(VK_CONTROL)&0x8000)?1:0)|((GetAsyncKeyState(VK_SHIFT)&0x8000)?2:0);}
extern "C" bool sy_scroll(int x,int y,int dx,int dy){
 HWND w=WindowFromPoint({x,y});if(!w)return false;
 DWORD pid=0;GetWindowThreadProcessId(w,&pid);
 if(pid==GetCurrentProcessId())return false;
 bool ok=true;
 if(dx)ok=PostMessageW(w,WM_MOUSEHWHEEL,MAKEWPARAM(0,dx>0?120:-120),MAKELPARAM(x,y));
 if(dy)ok=PostMessageW(w,WM_MOUSEWHEEL,MAKEWPARAM(0,dy>0?-120:120),MAKELPARAM(x,y))&&ok;
 return ok;
}
extern "C" bool sy_local(const char *title,float *pos){
  HWND win=sy_hwnd(title);POINT at;
  if(!win||!GetCursorPos(&at)||!ScreenToClient(win,&at))return false;
  auto f=96.f/GetDpiForWindow(win);pos[0]=at.x*f;pos[1]=at.y*f;return true;
}
static HWND lastWindow;
extern "C" void sy_pin_frame(const char *name,Screen s,uint32_t x,uint32_t y,uint32_t w,uint32_t h){
 if(auto window=sy_hwnd(name))
    SetWindowPos(window,HWND_TOPMOST,s.left+int(x),s.top+int(y),int(w),int(h),SWP_NOACTIVATE);
}
extern "C" bool sy_overlay(const char *name,int mode,int x,int y,int w,int h,bool active){
 HWND hwnd=sy_hwnd(name);if(!hwnd)return false;
 if(!mode){
   if(auto bar=sy_hwnd("Shunying | Tools");bar&&GetWindow(bar,GW_OWNER)==hwnd)SetWindowLongPtrW(bar,GWLP_HWNDPARENT,0);
   ShowWindow(hwnd,SW_HIDE);return true;
 }
 if(!SetWindowDisplayAffinity(hwnd,WDA_EXCLUDEFROMCAPTURE))return false;
 BOOL no=TRUE;DwmSetWindowAttribute(hwnd,DWMWA_TRANSITIONS_FORCEDISABLED,&no,sizeof(no));
 LONG_PTR style=GetWindowLongPtrW(hwnd,GWL_EXSTYLE)|WS_EX_TOOLWINDOW;
 if(mode!=3)style|=WS_EX_LAYERED;
 if(mode==4||(mode==1&&!active))style|=WS_EX_TRANSPARENT|WS_EX_NOACTIVATE;
 if(mode==1&&active)style&=~(WS_EX_TRANSPARENT|WS_EX_NOACTIVATE);
 SetWindowLongPtrW(hwnd,GWL_EXSTYLE,style);
 if(mode==1&&active){
    HWND old=GetForegroundWindow();DWORD proc=0;GetWindowThreadProcessId(old,&proc);
    if(proc!=GetCurrentProcessId())lastWindow=old;
 }
 if(!SetWindowPos(hwnd,HWND_TOPMOST,x,y,w,h,SWP_NOACTIVATE))return false;
 if(mode==4){
   if(HWND bar=sy_hwnd("Shunying | Panorama"))
     SetWindowPos(bar,HWND_TOPMOST,0,0,0,0,SWP_NOACTIVATE|SWP_NOSIZE|SWP_NOMOVE);
 }
 if(mode==1&&active&&IsWindowVisible(hwnd))SetForegroundWindow(hwnd);
 HWND tools=sy_hwnd("Shunying | Tools"),board=sy_hwnd("Shunying | Ink");
 if(tools&&board){
   SetWindowLongPtrW(tools,GWLP_HWNDPARENT,(LONG_PTR)board);
   SetWindowPos(tools,HWND_TOPMOST,0,0,0,0,SWP_NOACTIVATE|SWP_NOSIZE|SWP_NOMOVE);
 }
 return true;
}
extern "C" void sy_unfocus(){if(IsWindow(lastWindow))SetForegroundWindow(lastWindow);lastWindow=nullptr;}
extern "C" void shunying_windows_opacity(HWND,float);
extern "C" void sy_opacity(const char* name,float a){auto w=sy_hwnd(name);if(w)shunying_windows_opacity(w,a);}
extern "C" bool sy_choose(char *p,size_t cap){
 Microsoft::WRL::ComPtr<IFileOpenDialog> dialog;
 if(FAILED(CoCreateInstance(CLSID_FileOpenDialog,nullptr,CLSCTX_INPROC_SERVER,IID_PPV_ARGS(&dialog))))return false;
 dialog->SetOptions(FOS_PICKFOLDERS|FOS_FORCEFILESYSTEM|FOS_NOCHANGEDIR);
 if(FAILED(dialog->Show(GetForegroundWindow())))return false;
 Microsoft::WRL::ComPtr<IShellItem> path; PWSTR raw=nullptr;
 if(FAILED(dialog->GetResult(&path))||FAILED(path->GetDisplayName(SIGDN_FILESYSPATH,&raw)))return false;
 int n=WideCharToMultiByte(CP_UTF8,0,raw,-1,p,(int)cap,nullptr,nullptr);CoTaskMemFree(raw);return n>0;
}

extern "C" int sy_login(int enable){
 constexpr auto section=L"Software\\Microsoft\\Windows\\CurrentVersion\\Run";
#ifdef SHUNYING_INSTALLED
 constexpr auto name=L"Shunying";
#else
 constexpr auto name=L"ShunyingLabPreview02";
#endif
 HKEY key=nullptr;
 if(RegOpenKeyExW(HKEY_CURRENT_USER,section,0,enable<0?KEY_QUERY_VALUE:KEY_SET_VALUE,&key)!=ERROR_SUCCESS)return -1;
 struct Close{HKEY key;~Close(){RegCloseKey(key);}}close{key};
 if(enable<0)return RegQueryValueExW(key,name,nullptr,nullptr,nullptr,nullptr)==ERROR_SUCCESS;
 if(enable==0){auto result=RegDeleteValueW(key,name);return result==ERROR_SUCCESS||result==ERROR_FILE_NOT_FOUND?0:-1;}
 wchar_t path[32768];if(!GetModuleFileNameW(nullptr,path,32768))return -1;
 std::wstring arg=std::wstring(L"\"")+path+L"\" --background";
 return RegSetValueExW(key,name,0,REG_SZ,(const BYTE*)arg.c_str(),DWORD((arg.size()+1)*2))==ERROR_SUCCESS?1:-1;
}
extern "C" void sy_language(uint8_t *dst,int n){
 wchar_t name[LOCALE_NAME_MAX_LENGTH]{};
 if(LCIDToLocaleName(MAKELCID(GetUserDefaultUILanguage(),SORT_DEFAULT),name,LOCALE_NAME_MAX_LENGTH,0))
    WideCharToMultiByte(CP_UTF8,0,name,-1,reinterpret_cast<char*>(dst),n,nullptr,nullptr);
}

// Only run in an empty, noninteractive test session. Never touch the user's desktop.
extern "C" size_t sy_test_board(const char* path,const uint8_t *data,size_t n,void *context,Allocate allocate,bool *file){
 DWORD session=1,used=0;
 USEROBJECTFLAGS flags{};
 if(!ProcessIdToSessionId(GetCurrentProcessId(),&session)||session!=0||
    !GetUserObjectInformationW(GetProcessWindowStation(),UOI_FLAGS,&flags,sizeof(flags),&used)||
    (flags.dwFlags&WSF_VISIBLE)||CountClipboardFormats()!=0)return 0;
 if(!sy_copy(path,data,n))return 0;
 DWORD sequence=GetClipboardSequenceNumber();
 bool ok=IsClipboardFormatAvailable(CF_HDROP)&&!IsClipboardFormatAvailable(CF_DIB)
     &&!!IsClipboardFormatAvailable(RegisterClipboardFormatW(L"PNG"))==!!n
     &&!!IsClipboardFormatAvailable(RegisterClipboardFormatW(L"image/png"))==!!n;
 auto count=ok?sy_paste(context,allocate,file):0;
 Board cb;
 if(cb.ready&&GetClipboardSequenceNumber()==sequence)EmptyClipboard();
 return count;
}

#include <shlwapi.h>
#pragma comment(lib,"shlwapi.lib")

extern "C" bool sy_open_path(const wchar_t *path,bool reveal){
    auto launch=[](const wchar_t *file,const wchar_t *args){
        SHELLEXECUTEINFOW request{sizeof(request)};
        request.fMask=SEE_MASK_FLAG_NO_UI;
        request.lpFile=file;
        request.lpParameters=args;
        request.nShow=SW_SHOWNORMAL;
        return ShellExecuteExW(&request)!=FALSE;
    };
    if(!reveal)return launch(path,nullptr);
    // Ask Windows which handler is active. RustyFiles accepts Explorer's
    // select argument directly, without starting an intermediate Explorer.
    std::vector<wchar_t> handler(32768);
    DWORD length=static_cast<DWORD>(handler.size());
    if(SUCCEEDED(AssocQueryStringW(ASSOCF_NONE,ASSOCSTR_EXECUTABLE,L"Directory",L"open",handler.data(),&length))
        && _wcsicmp(PathFindFileNameW(handler.data()),L"rustyfiles.exe")==0){
        std::wstring args=std::wstring(L"/select,\"")+path+L"\"";
        return launch(handler.data(),args.c_str());
    }
    PIDLIST_ABSOLUTE item=nullptr;
    if(FAILED(SHParseDisplayName(path,nullptr,&item,0,nullptr)))return false;
    HRESULT result=SHOpenFolderAndSelectItems(item,0,nullptr,0);
    CoTaskMemFree(item);
    return SUCCEEDED(result);
}
