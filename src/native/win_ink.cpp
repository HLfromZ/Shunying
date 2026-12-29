// SPDX-License-Identifier: Apache-2.0
// Modified for Shunying since the 0.3.9 reference. See docs/lineage.json and NOTICE.txt.
// Native scrolling and right-click erasing for the two live annotation windows.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <windowsx.h>
#include <commctrl.h>
#include <new>

namespace {
using Wheel = bool (*)(const void*, float, float, float);
using Erase = bool (*)(const void*, float, float, bool);
struct Input {
    const void* state;
    Wheel wheel;
    Erase erase;
    HWND canvas = nullptr;
    HWND bar = nullptr;
    HHOOK right = nullptr;
    bool consumed = false;
};
thread_local Input* passive = nullptr;
constexpr UINT_PTR input_id = 0x53484e49;

bool over(HWND hwnd, POINT at, RECT& r) {
    return hwnd && IsWindowVisible(hwnd) && GetWindowRect(hwnd, &r) && PtInRect(&r, at);
}

HWND underlying(Input* input, POINT at) {
    RECT r;
    HWND target = GetTopWindow(nullptr);
    while (target) {
        auto flags = GetWindowLongPtrW(target, GWL_EXSTYLE);
        if (!((flags & WS_EX_NOACTIVATE) && (flags & WS_EX_NOREDIRECTIONBITMAP)) &&
            target != input->canvas && target != input->bar &&
            over(target, at, r) && !IsIconic(target) && IsWindowEnabled(target) &&
            !(flags & WS_EX_TRANSPARENT)) break;
        target = GetWindow(target, GW_HWNDNEXT);
    }
    // Deliver to the control under the pointer. DefWindowProc will bubble
    // wheel messages to the parent when the child does not scroll.
    while (target) {
        POINT local = at;
        if (!ScreenToClient(target, &local)) break;
        HWND next = ChildWindowFromPointEx(target, local,
            CWP_SKIPINVISIBLE | CWP_SKIPDISABLED | CWP_SKIPTRANSPARENT);
        if (!next || next == target) break;
        target = next;
    }
    return target;
}

LRESULT CALLBACK route(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp, UINT_PTR id, DWORD_PTR data) {
    Input* input = reinterpret_cast<Input*>(data);
    if (msg == WM_NCDESTROY) {
        if (hwnd == input->canvas) input->canvas = nullptr;
        if (hwnd == input->bar) input->bar = nullptr;
        RemoveWindowSubclass(hwnd, route, id);
    } else if (msg == WM_MOUSEWHEEL || msg == WM_MOUSEHWHEEL) {
        POINT at{GET_X_LPARAM(lp), GET_Y_LPARAM(lp)};
        RECT r;
        if (over(input->bar, at, r)) {
            const auto dpi = GetDpiForWindow(input->bar);
            const float scale = dpi ? 96.f / dpi : 1.f;
            if (input->wheel(input->state, (at.x-r.left)*scale, (at.y-r.top)*scale,
                             float(GET_WHEEL_DELTA_WPARAM(wp))/WHEEL_DELTA)) return 0;
        }
        if (HWND dest = underlying(input, at)) {
            // Preserve raw deltas (including partial notches), modifiers,
            // horizontal direction and signed virtual-desktop coordinates.
            PostMessageW(dest, msg, wp, lp);
        }
        return 0;
    }
    return DefSubclassProc(hwnd, msg, wp, lp);
}

// Enabled only while a click-through canvas has removable marks. Do not
// consume a context click unless a stroke actually lies under the pointer.
LRESULT CALLBACK right_click(int code, WPARAM wp, LPARAM lp) {
    Input* input = passive;
    if (code == HC_ACTION && input && (wp == WM_RBUTTONDOWN || wp == WM_RBUTTONUP)) {
        if (wp == WM_RBUTTONDOWN) {
            auto at = reinterpret_cast<const MSLLHOOKSTRUCT*>(lp)->pt;
            RECT r;
            input->consumed = !over(input->bar, at, r) && over(input->canvas, at, r)
                && input->erase(input->state, float(at.x-r.left)/(r.right-r.left),
                               float(at.y-r.top)/(r.bottom-r.top), true);
            if (input->consumed) return 1;
        } else if (input->consumed) {
            input->consumed = false;
            input->erase(input->state, 0, 0, false);
            return 1;
        }
    }
    return CallNextHookEx(nullptr, code, wp, lp);
}

struct Search { const wchar_t* title; HWND found; };
BOOL CALLBACK match(HWND hwnd, LPARAM context) {
    auto* find = reinterpret_cast<Search*>(context);
    wchar_t title[80]{};
    if (GetWindowTextW(hwnd, title, 80) && !wcscmp(find->title, title)) {
        find->found = hwnd;
        return FALSE;
    }
    return TRUE;
}
void attach(Input* input, HWND& slot, const wchar_t* name, bool needed) {
    if (!needed && slot) {
        RemoveWindowSubclass(slot, route, input_id);
        slot = nullptr;
    } else if (needed && !slot) {
        Search search{name, nullptr};
        EnumThreadWindows(GetCurrentThreadId(), match, reinterpret_cast<LPARAM>(&search));
        if (search.found && SetWindowSubclass(search.found, route, input_id, reinterpret_cast<DWORD_PTR>(input)))
            slot = search.found;
    }
}
void unhook(Input* input) {
    if (input->right) {
        UnhookWindowsHookEx(input->right);
        input->right = nullptr;
        input->consumed = false;
        if (passive == input) passive = nullptr;
    }
}
}

extern "C" Input* shunying_input_create(const void* state, Wheel wheel, Erase erase) {
    return new (std::nothrow) Input{state,wheel,erase};
}
extern "C" bool shunying_input_update(Input* input, bool drawing, bool toolbar, bool erasing) {
    attach(input, input->canvas, L"Shunying | Ink", drawing || erasing);
    attach(input, input->bar, L"Shunying | Tools", toolbar);
    if (!erasing || !input->canvas) unhook(input);
    else if (!input->right) {
        input->right = SetWindowsHookExW(WH_MOUSE_LL, right_click, GetModuleHandleW(nullptr), 0);
        if (input->right) passive = input;
    }
    return input->right != nullptr;
}
extern "C" void shunying_input_close(Input* input) {
    unhook(input);
    attach(input, input->canvas, nullptr, false);
    attach(input, input->bar, nullptr, false);
    delete input;
}
