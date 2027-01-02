// SPDX-License-Identifier: Apache-2.0
// GTK owns selections on one event loop. Screen pixels come from the Wayland
// desktop portal, never from the root window of the compatibility server.
#include <stdbool.h>
#include <stdint.h>
#include <unistd.h>
#include <locale.h>
#include <gtk/gtk.h>
#include <gdk/gdkx.h>
#include <X11/Xatom.h>
#include "../native/local_time.h"

typedef struct {
    uint32_t id;
    int32_t left, top;
    uint32_t w, h;
    float scale, range;
} SyScreen;
typedef struct {
    int x, y, w, h;
    uint64_t handle;
    uint32_t pid;
} Target;
typedef void (*Task)(void *);
typedef struct {
    GMutex lock;
    GCond done;
    Task run;
    void *arg;
    bool ready;
} Request;
static GThread *worker;
static GMainLoop *desktop_loop;
static GdkDisplay *gdk;
static Display *display;
static Display *pointer_display;
static gsize initialized;

static gboolean invoke(void *arg) {
    Request *r = arg;
    r->run(r->arg);
    g_mutex_lock(&r->lock);
    r->ready = true;
    g_cond_signal(&r->done);
    g_mutex_unlock(&r->lock);
    return G_SOURCE_REMOVE;
}
static gpointer run_loop(gpointer arg) {
    (void)arg;
    // Register before the first portal call so that the desktop can show
    // the installed application name on the system chooser.
    static GDBusConnection *bus;
    bus = g_bus_get_sync(G_BUS_TYPE_SESSION, NULL, NULL);
    if (bus) {
        GVariant *reply = g_dbus_connection_call_sync(
            bus, "org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop",
            "org.freedesktop.host.portal.Registry", "Register",
            g_variant_new("(sa{sv})", "dev.shunying.Shunying", NULL), NULL, G_DBUS_CALL_FLAGS_NONE, 2000,
            NULL, NULL);
        if (reply)
            g_variant_unref(reply);
    }
    gtk_disable_setlocale();
    if (gtk_init_check(NULL, NULL)) {
        gdk = gdk_display_get_default();
        if (GDK_IS_X11_DISPLAY(gdk))
            display = GDK_DISPLAY_XDISPLAY(gdk);
    }
    desktop_loop = g_main_loop_new(NULL, FALSE);
    g_main_loop_run(desktop_loop);
    g_main_loop_unref(desktop_loop);
    return NULL;
}
static void sy_linux_init(void) {
    if (g_once_init_enter(&initialized)) {
        XInitThreads();
        setlocale(LC_CTYPE, "");
        g_set_prgname("dev.shunying.Shunying");
        g_set_application_name("瞬影");
        if (g_getenv("DISPLAY"))
            pointer_display = XOpenDisplay(NULL);
        worker = g_thread_new("desktop", run_loop, NULL);
        g_once_init_leave(&initialized, 1);
    }
}
void sy_ui(Task fn, void *data) {
    sy_linux_init();
    if (g_thread_self() == worker) {
        fn(data);
        return;
    }
    Request r = {.run = fn, .arg = data};
    g_mutex_init(&r.lock);
    g_cond_init(&r.done);
    g_mutex_lock(&r.lock);
    g_idle_add_full(G_PRIORITY_DEFAULT, invoke, &r, NULL);
    while (!r.ready)
        g_cond_wait(&r.done, &r.lock);
    g_mutex_unlock(&r.lock);
    g_mutex_clear(&r.lock);
    g_cond_clear(&r.done);
}
static void ready(void *arg) { (void)arg; }
void sy_linux_start(void) { sy_ui(ready, NULL); }
static void stop(void *arg) {
    (void)arg;
    g_main_loop_quit(desktop_loop);
}
void sy_linux_shutdown(void) {
    if (!worker)
        return;
    sy_ui(stop, NULL);
    g_thread_join(worker);
}

void sy_language(uint8_t *buf, int n) {
    if (n > 0)
        g_strlcpy((char *)buf, g_get_language_names()[0], n);
}

bool sy_pointer(int *x, int *y) {
    if (!pointer_display)
        return false;
    Window root, child;
    unsigned int flags;
    int wx, wy;
    return XQueryPointer(pointer_display, DefaultRootWindow(pointer_display), &root, &child, x, y, &wx, &wy,
                         &flags);
}
int sy_modifiers(void) {
    if (!pointer_display)
        return 0;
    Window root, child;
    unsigned int flags = 0;
    int x, y, wx, wy;
    XQueryPointer(pointer_display, DefaultRootWindow(pointer_display), &root, &child, &x, &y, &wx, &wy,
                  &flags);
    return (flags & ControlMask ? 1 : 0) | (flags & ShiftMask ? 2 : 0);
}

typedef struct {
    SyScreen *screens;
    int max, count;
} Screens;
static void query_screens(void *arg) {
    Screens *s = arg;
    if (!gdk)
        return;
    int x = 0, y = 0;
    bool pointer = sy_pointer(&x, &y);
    int n = MIN(s->max, gdk_display_get_n_monitors(gdk));
    for (int i = 0; i < n; i++) {
        GdkMonitor *m = gdk_display_get_monitor(gdk, i);
        GdkRectangle r;
        gdk_monitor_get_geometry(m, &r);
        int k = gdk_monitor_get_scale_factor(m);
        SyScreen v = {i + 1, r.x * k, r.y * k, r.width * k, r.height * k, k, 1.f};
        if (i && pointer && x >= v.left && y >= v.top && x < v.left + (int)v.w && y < v.top + (int)v.h) {
            s->screens[i] = s->screens[0];
            s->screens[0] = v;
        } else
            s->screens[i] = v;
    }
    s->count = n;
}
int sy_screens(SyScreen *s, int limit) {
    Screens data = {s, limit, 0};
    sy_ui(query_screens, &data);
    return data.count;
}

static Atom atom(const char *s) { return XInternAtom(display, s, False); }
static unsigned char *property(Window win, const char *key, Atom type, unsigned long *count) {
    unsigned char *data = NULL;
    Atom actual;
    int format;
    unsigned long rest;
    *count = 0;
    if (XGetWindowProperty(display, win, atom(key), 0, 4096, False, type, &actual, &format, count, &rest,
                           &data) != Success ||
        actual != type || !*count) {
        if (data)
            XFree(data);
        *count = 0;
        return NULL;
    }
    return data;
}
static unsigned int owner(Window win) {
    unsigned long n;
    unsigned long *p = (unsigned long *)property(win, "_NET_WM_PID", XA_CARDINAL, &n);
    if (!p)
        return 0;
    unsigned int pid = *p;
    XFree(p);
    return pid;
}
static Window own_window(const char *title) {
    Window root = DefaultRootWindow(display), parent, *children = NULL, win = 0;
    unsigned int n;
    // Newly created windows may not yet appear in the WM's client list.
    if (!XQueryTree(display, root, &root, &parent, &children, &n))
        return None;
    for (int pass = 0; pass < 2 && !win; pass++) {
        for (unsigned int i = n; i > 0; i--) {
            Window w = children[i - 1];
            unsigned long count;
            char *name = (char *)property(w, "_NET_WM_NAME", atom("UTF8_STRING"), &count);
            bool match = name && strcmp(name, title) == 0;
            if (name)
                XFree(name);
            if (match && owner(w) == (unsigned int)getpid()) {
                win = w;
                break;
            }
        }
        if (children)
            XFree(children);
        children = NULL;
        if (!pass && !win) {
            unsigned long size;
            children = (Window *)property(root, "_NET_CLIENT_LIST_STACKING", XA_WINDOW, &size);
            n = size;
        }
    }
    return win;
}
typedef struct {
    Target *out;
    int max, count;
    bool own;
    Window parent;
    int x, y;
} Targets;
static void list_windows(void *arg) {
    Targets *t = arg;
    if (!display)
        return;
    gdk_x11_display_error_trap_push(gdk);
    Window root = DefaultRootWindow(display), *wins = NULL;
    unsigned long n = 0;
    if (t->parent) {
        Window parent;
        unsigned int count = 0;
        XQueryTree(display, t->parent, &root, &parent, &wins, &count);
        n = count;
    } else
        wins = (Window *)property(root, "_NET_CLIENT_LIST_STACKING", XA_WINDOW, &n);
    for (unsigned long i = n; i > 0 && t->count < t->max; i--) {
        Window w = wins[i - 1], child;
        XWindowAttributes a;
        if (!XGetWindowAttributes(display, w, &a) || a.map_state != IsViewable || a.width < 4 || a.height < 4)
            continue;
        unsigned int pid = owner(w);
        if (!t->own && pid == (unsigned int)getpid())
            continue;
        int x, y;
        if (!XTranslateCoordinates(display, w, root, 0, 0, &x, &y, &child))
            continue;
        if (t->parent && (t->x < x || t->y < y || t->x >= x + a.width || t->y >= y + a.height))
            continue;
        t->out[t->count++] = (Target){x, y, a.width, a.height, w, pid};
    }
    if (wins)
        XFree(wins);
    gdk_x11_display_error_trap_pop_ignored(gdk);
}
int sy_list(Target *out, int limit, bool own) {
    Targets t = {.out = out, .max = limit, .own = own};
    sy_ui(list_windows, &t);
    return t.count;
}
int sy_elements(Target top, int x, int y, Target *out, int limit) {
    Targets t = {.out = out, .max = limit, .own = true, .parent = top.handle, .x = x, .y = y};
    sy_ui(list_windows, &t);
    return t.count;
}
typedef struct {
    const char *name;
    int mode, x, y, w, h;
    float opacity;
    bool ok;
} Placement;
// KWin keeps normal toplevels below a focused fullscreen application.
// Treat transient sheets and their controls as popups on XWayland.
static bool temporary_sheet(const char *title) {
    const char *desktop = g_getenv("XDG_CURRENT_DESKTOP");
    return desktop && strstr(desktop, "KDE") &&
           (!strcmp(title, "Shunying | Canvas") || g_str_has_prefix(title, "Shunying | Display ") ||
            !strcmp(title, "Shunying | Panorama") || !strcmp(title, "Shunying | Scroll Frame") ||
            !strcmp(title, "Shunying | Ink") || !strcmp(title, "Shunying | Tools"));
}
static gboolean focus_canvas(gpointer name) {
    gdk_x11_display_error_trap_push(gdk);
    Window win = own_window(name);
    if (win) {
        if (temporary_sheet(name)) {
            XWindowAttributes a;
            if (XGetWindowAttributes(display, win, &a) && a.map_state == IsViewable) {
                XRaiseWindow(display, win);
                XSetInputFocus(display, win, RevertToParent, CurrentTime);
            }
        }
        XEvent event = {0};
        event.xclient.type = ClientMessage;
        event.xclient.window = win;
        event.xclient.message_type = atom("_NET_ACTIVE_WINDOW");
        event.xclient.format = 32;
        event.xclient.data.l[0] = 1;
        event.xclient.data.l[1] = CurrentTime;
        XSendEvent(display, DefaultRootWindow(display), False,
                   SubstructureRedirectMask | SubstructureNotifyMask, &event);
        XFlush(display);
    }
    gdk_x11_display_error_trap_pop_ignored(gdk);
    return G_SOURCE_REMOVE;
}
// The transparent drawing sheet takes focus after mapping. Keep its tools
// above it without taking focus away from the drawing surface.
static gboolean raise_tools(gpointer data) {
    (void)data;
    gdk_x11_display_error_trap_push(gdk);
    Window tools = own_window("Shunying | Tools");
    if (tools) {
        XEvent event = {0};
        event.xclient.type = ClientMessage;
        event.xclient.window = tools;
        event.xclient.message_type = atom("_NET_WM_STATE");
        event.xclient.format = 32;
        event.xclient.data.l[0] = 1; // _NET_WM_STATE_ADD
        event.xclient.data.l[1] = atom("_NET_WM_STATE_ABOVE");
        event.xclient.data.l[3] = 1;
        XSendEvent(display, DefaultRootWindow(display), False,
                   SubstructureRedirectMask | SubstructureNotifyMask, &event);
        XRaiseWindow(display, tools);
        XFlush(display);
    }
    gdk_x11_display_error_trap_pop_ignored(gdk);
    return G_SOURCE_REMOVE;
}
static void place(void *arg) {
    Placement *p = arg;
    if (!display) {
        p->ok = gdk != NULL;
        return;
    }
    gdk_x11_display_error_trap_push(gdk);
    Window win = own_window(p->name);
    if (win) {
        if (!p->mode)
            XUnmapWindow(display, win);
        else if (p->mode == -1) {
            unsigned long a = (unsigned long)(CLAMP(p->opacity, 0.f, 1.f) * 4294967295.);
            XChangeProperty(display, win, atom("_NET_WM_WINDOW_OPACITY"), XA_CARDINAL, 32, PropModeReplace,
                            (unsigned char *)&a, 1);
        } else {
            // The shadow of an opaque toolbar otherwise reaches into the
            // selected viewport on Mutter and spoils the next stitch.
            if (p->mode == 3) {
                const unsigned long edges[4] = {0, 0, 0, 0};
                XChangeProperty(display, win, atom("_GTK_FRAME_EXTENTS"), XA_CARDINAL, 32,
                                PropModeReplace, (const unsigned char *)edges, 4);
            }
            if (temporary_sheet(p->name)) {
                XSetWindowAttributes attr = {.override_redirect = True};
                XChangeWindowAttributes(display, win, CWOverrideRedirect, &attr);
            }
            XMoveResizeWindow(display, win, p->x, p->y, MAX(p->w, 1), MAX(p->h, 1));
            XRaiseWindow(display, win);
            if (!strcmp(p->name, "Shunying | Ink") || !strcmp(p->name, "Shunying | Tools"))
                g_timeout_add(35, raise_tools, NULL);
            if (p->mode == 5)
                g_timeout_add_full(G_PRIORITY_DEFAULT, 35, focus_canvas, g_strdup(p->name), g_free);
        }
        XFlush(display);
        p->ok = true;
    }
    gdk_x11_display_error_trap_pop_ignored(gdk);
}
void sy_place(const char *name, SyScreen screen, bool focus) {
    bool activate = focus || (temporary_sheet(name) && !strcmp(name, "Shunying | Canvas"));
    Placement p = {name, activate ? 5 : 1, screen.left, screen.top, screen.w, screen.h, 1, false};
    sy_ui(place, &p);
}
void sy_pin_frame(const char *name, SyScreen s, uint32_t x, uint32_t y, uint32_t w, uint32_t h) {
    Placement p = {name, 1, s.left + (int)x, s.top + (int)y, w, h, 1, false};
    sy_ui(place, &p);
}
bool sy_overlay(const char *name, int mode, int x, int y, int w, int h, bool active) {
    (void)active;
    Placement p = {name, mode, x, y, w, h, 1, false};
    sy_ui(place, &p);
    return p.ok;
}
void sy_opacity(const char *name, float a) {
    Placement p = {.name = name, .mode = -1, .opacity = a};
    sy_ui(place, &p);
}
// A core X11 wheel event can be delivered to an XWayland client only.
// Wayland surfaces keep their own input; users may scroll them manually.
typedef struct {
    int x, y, button;
    bool ok;
} Scroll;
static void send_wheel(void *arg) {
    Scroll *s = arg;
    if (!display)
        return;
    gdk_x11_display_error_trap_push(gdk);
    Window root = DefaultRootWindow(display), to = root, child;
    int x, y;
    for (int i = 0; i < 20; i++) {
        if (!XTranslateCoordinates(display, root, to, s->x, s->y, &x, &y, &child))
            break;
        if (child == None)
            break;
        if (owner(child) == (unsigned int)getpid()) {
            to = None;
            break;
        }
        to = child;
    }
    if (to != None && to != root) {
        XEvent e = {0};
        e.xbutton = (XButtonEvent){.type = ButtonPress,
                                   .display = display,
                                   .window = to,
                                   .root = root,
                                   .x = x,
                                   .y = y,
                                   .x_root = s->x,
                                   .y_root = s->y,
                                   .button = s->button,
                                   .same_screen = True};
        s->ok = XSendEvent(display, to, True, ButtonPressMask, &e) != 0;
        e.type = ButtonRelease;
        XSendEvent(display, to, True, ButtonReleaseMask, &e);
        XFlush(display);
    }
    if (gdk_x11_display_error_trap_pop(gdk))
        s->ok = false;
}
bool sy_scroll(int x, int y, int dx, int dy) {
    Scroll s = {x, y, dx ? (dx > 0 ? 7 : 6) : (dy > 0 ? 5 : 4), false};
    sy_ui(send_wheel, &s);
    return s.ok;
}

typedef struct {
    const char *path;
    const uint8_t *data;
    size_t size;
    bool ok;
} Write;
typedef struct {
    char *uri;
    GBytes *png;
} Files;
static void free_files(GtkClipboard *clip, gpointer data) {
    (void)clip;
    Files *f = data;
    g_free(f->uri);
    g_clear_pointer(&f->png, g_bytes_unref);
    g_free(f);
}
static void provide(GtkClipboard *clip, GtkSelectionData *sel, guint which, gpointer data) {
    (void)clip;
    Files *f = data;
    if (which == 1) {
        gchar *list[] = {f->uri, NULL};
        gtk_selection_data_set_uris(sel, list);
    } else {
        gsize n;
        const guchar *bytes = g_bytes_get_data(f->png, &n);
        gtk_selection_data_set(sel, gtk_selection_data_get_target(sel), 8, bytes, (int)n);
    }
}
static void copy_to(GtkClipboard *clip, Write *args) {
    if (args->size > G_MAXINT)
        return;
    if (!args->path) {
        gtk_clipboard_set_text(clip, (const char *)args->data, (int)args->size);
        args->ok = true;
        return;
    }
    Files *f = g_new0(Files, 1);
    f->uri = g_filename_to_uri(args->path, NULL, NULL);
    if (!f->uri) {
        free_files(clip, f);
        return;
    }
    GtkTargetEntry targets[] = {{"text/uri-list", 0, 1}, {"image/png", 0, 2}};
    if (args->size)
        f->png = g_bytes_new(args->data, args->size);
    args->ok = gtk_clipboard_set_with_data(clip, targets, args->size ? 2 : 1, provide, free_files, f);
    if (!args->ok)
        free_files(clip, f);
}
static void copy_work(void *arg) {
    if (!gdk)
        return;
    GtkClipboard *clip = gtk_clipboard_get(GDK_SELECTION_CLIPBOARD);
    copy_to(clip, arg);
    if (((Write *)arg)->ok)
        gtk_clipboard_set_can_store(clip, NULL, 0);
}
bool sy_copy(const char *path, const uint8_t *data, size_t n) {
    Write arg = {path, data, n, false};
    sy_ui(copy_work, &arg);
    return arg.ok;
}
typedef uint8_t *(*Allocate)(void *, size_t);
typedef struct {
    void *ctx;
    Allocate alloc;
    bool *file;
    size_t size;
    Write *test;
} Read;
static void paste_work(void *arg) {
    if (!gdk)
        return;
    Read *r = arg;
    GtkClipboard *clip = gtk_clipboard_get(r->test ? gdk_atom_intern_static_string("SHUNYING_PRIVATE_TEST")
                                                   : GDK_SELECTION_CLIPBOARD);
    if (r->test) {
        copy_to(clip, r->test);
        if (!r->test->ok)
            return;
    }
    const char *types[] = {"image/png", "image/jpeg", "image/bmp"};
    *r->file = false;
    for (unsigned i = 0; i < G_N_ELEMENTS(types) && !r->size; i++) {
        GtkSelectionData *sel =
            gtk_clipboard_wait_for_contents(clip, gdk_atom_intern_static_string(types[i]));
        if (!sel)
            continue;
        gint n = gtk_selection_data_get_length(sel);
        if (n > 0) {
            uint8_t *out = r->alloc(r->ctx, n);
            if (out) {
                memcpy(out, gtk_selection_data_get_data(sel), n);
                r->size = n;
            }
        }
        gtk_selection_data_free(sel);
    }
    if (!r->size) {
        gchar **uris = gtk_clipboard_wait_for_uris(clip);
        if (uris && uris[0]) {
            gchar *name = g_filename_from_uri(uris[0], NULL, NULL);
            if (name) {
                size_t n = strlen(name);
                uint8_t *out = r->alloc(r->ctx, n);
                if (out) {
                    memcpy(out, name, n);
                    r->size = n;
                    *r->file = true;
                }
                g_free(name);
            }
        }
        g_strfreev(uris);
    }
    if (r->test)
        gtk_clipboard_clear(clip);
}
size_t sy_paste(void *ctx, Allocate allocate, bool *file) {
    Read arg = {ctx, allocate, file, 0, NULL};
    sy_ui(paste_work, &arg);
    return arg.size;
}
size_t sy_test_board(const char *path, const uint8_t *data, size_t n, void *ctx, Allocate alloc, bool *file) {
    Write test = {path, data, n, false};
    Read arg = {ctx, alloc, file, 0, &test};
    sy_ui(paste_work, &arg);
    return arg.size;
}

typedef struct {
    char *buf;
    int len;
    bool ok;
} Folder;
static void choose_folder(void *arg) {
    if (!gdk)
        return;
    Folder *dest = arg;
    GtkFileChooserNative *dlg =
        gtk_file_chooser_native_new("保存位置", NULL, GTK_FILE_CHOOSER_ACTION_SELECT_FOLDER, "选择", "取消");
    if (gtk_native_dialog_run(GTK_NATIVE_DIALOG(dlg)) == GTK_RESPONSE_ACCEPT) {
        gchar *path = gtk_file_chooser_get_filename(GTK_FILE_CHOOSER(dlg));
        if (path && strlen(path) < (size_t)dest->len) {
            g_strlcpy(dest->buf, path, dest->len);
            dest->ok = true;
        }
        g_free(path);
    }
    g_object_unref(dlg);
}
bool sy_choose(char *buf, int n) {
    Folder arg = {buf, n, false};
    sy_ui(choose_folder, &arg);
    return arg.ok;
}
bool sy_open_path(const char *path, bool reveal) {
    g_autofree char *uri = g_filename_to_uri(path, NULL, NULL);
    if (!uri)
        return false;
    if (reveal) {
        g_autoptr(GDBusConnection) bus = g_bus_get_sync(G_BUS_TYPE_SESSION, NULL, NULL);
        const char *list[] = {uri, NULL};
        if (bus) {
            g_autoptr(GVariant) reply = g_dbus_connection_call_sync(
                bus, "org.freedesktop.FileManager1", "/org/freedesktop/FileManager1",
                "org.freedesktop.FileManager1", "ShowItems", g_variant_new("(^ass)", list, ""), NULL,
                G_DBUS_CALL_FLAGS_NONE, 2500, NULL, NULL);
            if (reply)
                return true;
        }
        g_autofree char *dir = g_path_get_dirname(path);
        g_free(uri);
        uri = g_filename_to_uri(dir, NULL, NULL);
    }
    return uri && g_app_info_launch_default_for_uri(uri, NULL, NULL);
}
int sy_login(int enabled) {
    g_autofree char *folder = g_build_filename(g_get_user_config_dir(), "autostart", NULL);
    g_autofree char *file = g_build_filename(folder, "dev.shunying.Shunying.desktop", NULL);
    if (enabled < 0)
        return g_file_test(file, G_FILE_TEST_IS_REGULAR);
    if (!enabled)
        return (!g_file_test(file, G_FILE_TEST_EXISTS) || unlink(file) == 0) ? 0 : -1;
    if (g_mkdir_with_parents(folder, 0700))
        return -1;
    g_autofree char *exe = g_file_read_link("/proc/self/exe", NULL);
    if (!exe || strpbrk(exe, "%\n\r\"$\x60\\"))
        return -1;
    g_autofree char *s =
        g_strdup_printf("[Desktop Entry]\nType=Application\nName=瞬影\nExec=\"%s\" --background\n", exe);
    return g_file_set_contents(file, s, -1, NULL) ? 1 : -1;
}
