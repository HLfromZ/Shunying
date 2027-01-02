// SPDX-License-Identifier: Apache-2.0
#include <libportal/portal.h>
#include <libportal/globalshortcuts.h>
#include <stdbool.h>
#include <stdint.h>
#include <string.h>
extern void sy_ui(void (*fn)(void *), void *data);
typedef void (*Notify)(uint32_t);
typedef struct {
    GPtrArray *keys;
    bool interactive;
    Notify notify;
    unsigned id;
} Setup;
static XdpGlobalShortcutsSession *session;
static gint count, status;
static Notify wake;
static void report(int state) {
    g_atomic_int_set(&status, state);
    if (wake)
        wake(UINT32_MAX);
}
int sy_key_status(void) { return g_atomic_int_get(&status); }
static unsigned generation;
static const char *names[] = {"shot", "film", "paste", "screen-ink", "record-ink"};
static const char *labels[] = {"截图", "开始或停止录屏", "剪贴板贴图", "屏幕标注", "录屏标注"};

static void activated(XdpGlobalShortcutsSession *s, const char *id, guint64 time, GVariant *options,
                      gpointer data) {
    (void)time;
    (void)options;
    if (s != session)
        return;
    for (unsigned i = 0; i < G_N_ELEMENTS(names); i++) {
        if (!strcmp(id, names[i])) {
            ((Notify)data)(i);
            break;
        }
    }
}
static void release(Setup *setup) {
    g_ptr_array_unref(setup->keys);
    g_free(setup);
}
static void changed(XdpGlobalShortcutsSession *s, GPtrArray *assigned, gpointer data) {
    (void)data;
    if (s == session) {
        g_atomic_int_set(&count, assigned->len);
        report(assigned->len ? 2 : -2);
        if (g_getenv("SHUNYING_TRACE"))
            g_message("GlobalShortcuts active: %u", assigned->len);
    }
}
static void bound(GObject *obj, GAsyncResult *result, gpointer data) {
    g_autoptr(GError) err = NULL;
    g_autoptr(GPtrArray) items =
        xdp_global_shortcuts_session_bind_shortcuts_finish(XDP_GLOBAL_SHORTCUTS_SESSION(obj), result, &err);
    if (items)
        changed(XDP_GLOBAL_SHORTCUTS_SESSION(obj), items, NULL);
    else if (obj == G_OBJECT(session)) {
        report(-2);
        g_message("GlobalShortcuts: %s", err->message);
    }
    release(data);
}
// GNOME lists the shortcuts bound to the running session only. Check the
// desktop's saved application IDs without reading or modifying any key values.
static bool gnome_saved(void) {
    GSettingsSchemaSource *src = g_settings_schema_source_get_default();
    if (!src)
        return false;
    g_autoptr(GSettingsSchema) schema =
        g_settings_schema_source_lookup(src, "org.gnome.settings-daemon.global-shortcuts", TRUE);
    if (!schema || !g_settings_schema_has_key(schema, "applications"))
        return false;
    g_autoptr(GSettings) prefs = g_settings_new_full(schema, NULL, NULL);
    g_auto(GStrv) apps = g_settings_get_strv(prefs, "applications");
    return g_strv_contains((const gchar *const *)apps, "dev.shunying.Shunying");
}
static void bind_keys(Setup *setup) {
    if (setup->id == generation && session)
        xdp_global_shortcuts_session_bind_shortcuts(session, setup->keys, "", NULL, bound, setup);
    else
        release(setup);
}
typedef struct {
    Setup *setup;
    guint timer, watch;
} Provider;
static void provider_ready(GDBusConnection *bus, const char *name, const char *owner, gpointer data) {
    (void)bus;
    (void)name;
    (void)owner;
    Provider *wait = data;
    g_source_remove(wait->timer);
    g_bus_unwatch_name(wait->watch);
    bind_keys(wait->setup);
    g_free(wait);
}
static gboolean provider_timeout(gpointer data) {
    Provider *wait = data;
    g_bus_unwatch_name(wait->watch);
    if (wait->setup->id == generation)
        report(-2);
    release(wait->setup);
    g_free(wait);
    return G_SOURCE_REMOVE;
}
// On minimal GNOME installations the optional upstream settings dialog
// can be installed privately. Never replace the system D-Bus provider.
static bool start_dialog(Setup *setup) {
    const char *name = "gnome-control-center-global-shortcuts-provider";
    if (g_file_test("/usr/share/dbus-1/services/org.gnome.Settings.GlobalShortcutsProvider.service",
                    G_FILE_TEST_EXISTS))
        return false;
    g_autofree char *path = g_build_filename(g_get_home_dir(), ".local", "lib", "shunying-gnome", name, NULL);
    if (!g_file_test(path, G_FILE_TEST_IS_EXECUTABLE))
        return false;
    g_autoptr(GSubprocessLauncher) launcher = g_subprocess_launcher_new(G_SUBPROCESS_FLAGS_NONE);
    const char *socket = g_getenv("SHUNYING_WAYLAND_DISPLAY");
    if (socket)
        g_subprocess_launcher_setenv(launcher, "WAYLAND_DISPLAY", socket, TRUE);
    g_autoptr(GSubprocess) child = g_subprocess_launcher_spawn(launcher, NULL, path, NULL);
    if (!child)
        return false;
    Provider *wait = g_new0(Provider, 1);
    wait->setup = setup;
    wait->watch = g_bus_watch_name(G_BUS_TYPE_SESSION, "org.gnome.Settings.GlobalShortcutsProvider",
                                   G_BUS_NAME_WATCHER_FLAGS_NONE, provider_ready, NULL, wait, NULL);
    wait->timer = g_timeout_add_seconds(4, provider_timeout, wait);
    return true;
}
static void listed(GObject *obj, GAsyncResult *result, gpointer data) {
    Setup *setup = data;
    g_autoptr(GError) err = NULL;
    g_autoptr(GPtrArray) old =
        xdp_global_shortcuts_session_list_shortcuts_finish(XDP_GLOBAL_SHORTCUTS_SESSION(obj), result, &err);
    if (obj != G_OBJECT(session) || setup->id != generation) {
        release(setup);
        return;
    }
    const char *desktop = g_getenv("XDG_CURRENT_DESKTOP");
    bool gnome = desktop && strstr(desktop, "GNOME");
    bool existing = (old && old->len) || (gnome && gnome_saved());
    if (g_getenv("SHUNYING_TRACE"))
        g_message("GlobalShortcuts found %u previous bindings", old ? old->len : 0);
    // Startup only restores existing assignments. A fresh binding dialog
    // belongs to the user's explicit Save and Apply action.
    if ((setup->interactive || existing) && setup->keys->len) {
        if (!gnome || !start_dialog(setup))
            bind_keys(setup);
    } else {
        report(!setup->keys->len ? 1 : err ? -2 : 0);
        release(setup);
    }
}
static void created(GObject *obj, GAsyncResult *result, gpointer data) {
    Setup *setup = data;
    g_autoptr(GError) err = NULL;
    XdpGlobalShortcutsSession *s =
        xdp_portal_create_global_shortcuts_session_finish(XDP_PORTAL(obj), result, &err);
    if (!s) {
        if (setup->id == generation)
            report(-2);
        g_message("GlobalShortcuts: %s", err->message);
        release(setup);
        return;
    }
    if (setup->id != generation) {
        xdp_global_shortcuts_session_close(s);
        g_object_unref(s);
        release(setup);
        return;
    }
    session = s;
    g_signal_connect(s, "activated", G_CALLBACK(activated), setup->notify);
    g_signal_connect(s, "shortcuts-changed", G_CALLBACK(changed), NULL);
    xdp_global_shortcuts_session_list_shortcuts(s, NULL, listed, setup);
}
static void begin(void *data) {
    Setup *setup = data;
    setup->id = ++generation;
    wake = setup->notify;
    report(-1);
    if (session) {
        xdp_global_shortcuts_session_close(session);
        g_clear_object(&session);
    }
    g_atomic_int_set(&count, 0);
    static XdpPortal *portal;
    if (!portal)
        portal = xdp_portal_new();
    xdp_portal_create_global_shortcuts_session(portal, NULL, created, setup);
}
unsigned sy_key_count(void) { return g_atomic_int_get(&count); }
void sy_keys(const char **keys, bool interactive, Notify notify) {
    Setup *setup = g_new0(Setup, 1);
    setup->keys = g_ptr_array_new_with_free_func((GDestroyNotify)xdp_global_shortcut_free);
    setup->notify = notify;
    setup->interactive = interactive;
    for (unsigned i = 0; i < G_N_ELEMENTS(names); i++) {
        if (*keys[i])
            g_ptr_array_add(setup->keys, xdp_global_shortcut_new(names[i], labels[i], keys[i]));
    }
    sy_ui(begin, setup);
}
