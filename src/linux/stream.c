// SPDX-License-Identifier: Apache-2.0
// The portal supplies an already scoped remote FD and the permitted source.
// A stream has one consumer. Its callback retains no compositor-owned buffer.
#include <libportal/portal.h>
#include <pipewire/pipewire.h>
#include <spa/param/video/format-utils.h>
#include <spa/buffer/meta.h>
#include <pulse/pulseaudio.h>
#include <stdint.h>
#include <unistd.h>
#include <errno.h>
#include <stdbool.h>
#include <string.h>

extern void sy_ui(void (*fn)(void *), void *data);
typedef struct {
    uint32_t width, height, format, transfer, primaries;
    uint64_t time;
    const uint8_t *bytes;
    size_t size;
} Frame;
typedef struct {
    GMutex lock;
    GCond ready;
    bool done, cursor;
    XdpPortal *portal;
    XdpSession *session;
    GCancellable *cancel;
    guint timeout;
    int fd;
    uint32_t node;
    uint64_t serial;
    int x, y, logical_w, logical_h;
    char *restore, *failure;
    struct pw_thread_loop *loop;
    struct pw_context *context;
    struct pw_core *core;
    struct pw_stream *stream;
    struct spa_video_info_raw info;
    struct spa_hook hook;
    bool running, failed, pending;
    uint8_t *front, *back;
    size_t cap_front, cap_back;
    Frame latest;
} Cast;

static void complete(Cast *s, const char *failure) {
    if (s->timeout) {
        g_source_remove(s->timeout);
        s->timeout = 0;
    }
    if (failure)
        s->failure = g_strdup(failure);
    g_mutex_lock(&s->lock);
    s->done = true;
    g_cond_signal(&s->ready);
    g_mutex_unlock(&s->lock);
}
static void started(GObject *obj, GAsyncResult *result, gpointer data) {
    (void)obj;
    Cast *s = data;
    g_autoptr(GError) err = NULL;
    if (!xdp_session_start_finish(s->session, result, &err)) {
        complete(s, err ? err->message : "已取消选择屏幕");
        return;
    }
    g_autoptr(GVariant) streams = xdp_session_get_streams(s->session);
    if (!streams || g_variant_n_children(streams) != 1) {
        complete(s, "请选择一个显示器");
        return;
    }
    g_autoptr(GVariant) properties = NULL;
    g_variant_get_child(streams, 0, "(u@a{sv})", &s->node, &properties);
    g_variant_lookup(properties, "position", "(ii)", &s->x, &s->y);
    g_variant_lookup(properties, "size", "(ii)", &s->logical_w, &s->logical_h);
    g_variant_lookup(properties, "pipewire-serial", "t", &s->serial);
    s->fd = xdp_session_open_pipewire_remote(s->session);
    g_free(s->restore);
    s->restore = xdp_session_get_restore_token(s->session);
    complete(s, s->fd < 0 ? "无法连接 PipeWire" : NULL);
}
static void created(GObject *obj, GAsyncResult *result, gpointer data) {
    (void)obj;
    Cast *s = data;
    g_autoptr(GError) err = NULL;
    s->session = xdp_portal_create_screencast_session_finish(s->portal, result, &err);
    if (!s->session) {
        complete(s, err ? err->message : "桌面未提供屏幕共享接口");
        return;
    }
    xdp_session_start(s->session, NULL, s->cancel, started, s);
}
static gboolean timed_out(void *data) {
    Cast *s = data;
    s->timeout = 0;
    g_cancellable_cancel(s->cancel);
    return G_SOURCE_REMOVE;
}
static void request(void *data) {
    Cast *s = data;
    s->portal = xdp_portal_new();
    s->cancel = g_cancellable_new();
    s->timeout = g_timeout_add_seconds(120, timed_out, s);
    xdp_portal_create_screencast_session(s->portal, XDP_OUTPUT_MONITOR, XDP_SCREENCAST_FLAG_NONE,
                                         s->cursor ? XDP_CURSOR_MODE_EMBEDDED : XDP_CURSOR_MODE_HIDDEN,
                                         XDP_PERSIST_MODE_PERSISTENT, s->restore, s->cancel, created, s);
}
static void release(void *data) {
    Cast *s = data;
    if (s->session) {
        xdp_session_close(s->session);
        g_object_unref(s->session);
    }
    g_clear_object(&s->cancel);
    g_clear_object(&s->portal);
}
static void signal_failure(Cast *s) {
    s->failed = true;
    pw_thread_loop_signal(s->loop, false);
}
static void state_changed(void *data, enum pw_stream_state old, enum pw_stream_state state,
                          const char *error) {
    Cast *s = data;
    (void)error;
    if (state == PW_STREAM_STATE_ERROR ||
        (state == PW_STREAM_STATE_UNCONNECTED && old != PW_STREAM_STATE_UNCONNECTED))
        signal_failure(s);
}
static void param(void *data, uint32_t id, const struct spa_pod *pod) {
    Cast *s = data;
    if (id != SPA_PARAM_Format || !pod)
        return;
    memset(&s->info, 0, sizeof(s->info));
    if (spa_format_video_raw_parse(pod, &s->info) < 0) {
        signal_failure(s);
        return;
    }
    uint8_t storage[512];
    struct spa_pod_builder b = SPA_POD_BUILDER_INIT(storage, sizeof(storage));
    const struct spa_pod *params[] = {spa_pod_builder_add_object(
        &b, SPA_TYPE_OBJECT_ParamBuffers, SPA_PARAM_Buffers, SPA_PARAM_BUFFERS_dataType,
        SPA_POD_CHOICE_FLAGS_Int((1 << SPA_DATA_MemFd) | (1 << SPA_DATA_MemPtr)))};
    pw_stream_update_params(s->stream, params, 1);
}
static uint32_t pixel_format(enum spa_video_format f) {
    switch (f) {
    case SPA_VIDEO_FORMAT_BGRx:
    case SPA_VIDEO_FORMAT_BGRA:
        return 1;
    case SPA_VIDEO_FORMAT_RGBx:
    case SPA_VIDEO_FORMAT_RGBA:
        return 2;
    case SPA_VIDEO_FORMAT_xRGB_210LE:
    case SPA_VIDEO_FORMAT_ARGB_210LE:
        return 3;
    case SPA_VIDEO_FORMAT_xBGR_210LE:
    case SPA_VIDEO_FORMAT_ABGR_210LE:
        return 4;
    case SPA_VIDEO_FORMAT_RGBA_F16:
        return 5;
    default:
        return 0;
    }
}
static void process(void *data) {
    Cast *s = data;
    struct pw_buffer *buf = NULL, *next;
    while ((next = pw_stream_dequeue_buffer(s->stream))) {
        if (buf)
            pw_stream_queue_buffer(s->stream, buf);
        buf = next;
    }
    if (!buf)
        return;
    struct spa_buffer *b = buf->buffer;
    if (!b || !b->n_datas)
        goto done;
    const struct spa_data *d = &b->datas[0];
    const struct spa_chunk *c = d->chunk;
    if (!d->data || !c || !c->size || (c->flags & SPA_CHUNK_FLAG_CORRUPTED))
        goto done;
    uint32_t w = s->info.size.width, h = s->info.size.height, f = pixel_format(s->info.format);
    size_t row = (size_t)w * (f == 5 ? 8 : 4);
    if (!f || !w || !h || w > 32768 || h > 32768 || (uint64_t)w * h > 134217728) {
        signal_failure(s);
        goto done;
    }
    size_t step = c->stride ? llabs((long long)c->stride) : row;
    size_t end = (h - 1) * step + row;
    if (step < row || c->offset > d->maxsize || end > d->maxsize - c->offset || end > c->size)
        goto done;
    if (s->cap_back < row * h) {
        uint8_t *p = g_try_realloc(s->back, row * h);
        if (!p) {
            signal_failure(s);
            goto done;
        }
        s->back = p;
        s->cap_back = row * h;
    }
    const uint8_t *base = (const uint8_t *)d->data + c->offset;
    if (step == row && c->stride >= 0)
        memcpy(s->back, base, row * h);
    else
        for (uint32_t y = 0; y < h; y++)
            memcpy(s->back + row * y, base + step * (c->stride < 0 ? h - 1 - y : y), row);
    struct spa_meta_header *hdr = spa_buffer_find_meta_data(b, SPA_META_Header, sizeof(*hdr));
    uint64_t ns = (hdr && hdr->pts > 0) ? (uint64_t)hdr->pts : (uint64_t)g_get_monotonic_time() * 1000;
    uint32_t tr = s->info.transfer_function;
    s->latest = (Frame){w,
                        h,
                        f,
                        tr == SPA_VIDEO_TRANSFER_SMPTE2084      ? 1
                        : tr == SPA_VIDEO_TRANSFER_GAMMA10      ? 2
                        : tr == SPA_VIDEO_TRANSFER_ARIB_STD_B67 ? 3
                                                                : 0,
                        s->info.color_primaries == SPA_VIDEO_COLOR_PRIMARIES_BT2020,
                        ns,
                        NULL,
                        row * h};
    s->pending = true;
    pw_thread_loop_signal(s->loop, false);
done:
    pw_stream_queue_buffer(s->stream, buf);
}
static const struct pw_stream_events events = {
    PW_VERSION_STREAM_EVENTS,
    .state_changed = state_changed,
    .param_changed = param,
    .process = process,
};
static bool connect_stream(Cast *s) {
    static gsize init;
    if (g_once_init_enter(&init)) {
        pw_init(NULL, NULL);
        g_once_init_leave(&init, 1);
    }
    s->loop = pw_thread_loop_new("shunying-video", NULL);
    if (!s->loop)
        return false;
    s->context = pw_context_new(pw_thread_loop_get_loop(s->loop), NULL, 0);
    if (!s->context)
        return false;
    s->core = pw_context_connect_fd(s->context, s->fd, NULL, 0);
    s->fd = -1;
    if (!s->core)
        return false;
    struct pw_properties *props = pw_properties_new(PW_KEY_MEDIA_TYPE, "Video", PW_KEY_MEDIA_CATEGORY,
                                                    "Capture", PW_KEY_MEDIA_ROLE, "Screen", NULL);
    if (s->serial)
        pw_properties_setf(props, PW_KEY_TARGET_OBJECT, "%" PRIu64, s->serial);
    s->stream = pw_stream_new(s->core, "Shunying", props);
    if (!s->stream)
        return false;
    pw_stream_add_listener(s->stream, &s->hook, &events, s);
    uint8_t storage[1024];
    struct spa_pod_builder b = SPA_POD_BUILDER_INIT(storage, sizeof(storage));
    const struct spa_pod *format = spa_pod_builder_add_object(
        &b, SPA_TYPE_OBJECT_Format, SPA_PARAM_EnumFormat, SPA_FORMAT_mediaType,
        SPA_POD_Id(SPA_MEDIA_TYPE_video), SPA_FORMAT_mediaSubtype, SPA_POD_Id(SPA_MEDIA_SUBTYPE_raw),
        SPA_FORMAT_VIDEO_format,
        SPA_POD_CHOICE_ENUM_Id(
            10, SPA_VIDEO_FORMAT_BGRx, SPA_VIDEO_FORMAT_RGBA_F16, SPA_VIDEO_FORMAT_xRGB_210LE,
            SPA_VIDEO_FORMAT_ARGB_210LE, SPA_VIDEO_FORMAT_xBGR_210LE, SPA_VIDEO_FORMAT_ABGR_210LE,
            SPA_VIDEO_FORMAT_BGRx, SPA_VIDEO_FORMAT_BGRA, SPA_VIDEO_FORMAT_RGBx, SPA_VIDEO_FORMAT_RGBA),
        SPA_FORMAT_VIDEO_framerate,
        SPA_POD_CHOICE_RANGE_Fraction(&SPA_FRACTION(0, 1), &SPA_FRACTION(0, 1), &SPA_FRACTION(360, 1)));
    if (pw_stream_connect(s->stream, PW_DIRECTION_INPUT, s->serial ? PW_ID_ANY : s->node,
                          PW_STREAM_FLAG_AUTOCONNECT | PW_STREAM_FLAG_MAP_BUFFERS |
                              PW_STREAM_FLAG_DONT_RECONNECT,
                          &format, 1) < 0)
        return false;
    s->running = pw_thread_loop_start(s->loop) == 0;
    return s->running;
}
void sy_cast_close(Cast *s) {
    if (s->running)
        pw_thread_loop_stop(s->loop);
    if (s->stream) {
        spa_hook_remove(&s->hook);
        pw_stream_destroy(s->stream);
    }
    if (s->core)
        pw_core_disconnect(s->core);
    if (s->context)
        pw_context_destroy(s->context);
    if (s->loop)
        pw_thread_loop_destroy(s->loop);
    if (s->fd >= 0)
        close(s->fd);
    if (s->portal)
        sy_ui(release, s);
    g_cond_clear(&s->ready);
    g_mutex_clear(&s->lock);
    g_free(s->restore);
    g_free(s->failure);
    g_free(s->front);
    g_free(s->back);
    g_free(s);
}
Cast *sy_cast_open(bool cursor, const char *token, int *area, char *updated, size_t max, char *msg,
                   size_t len) {
    Cast *s = g_new0(Cast, 1);
    g_mutex_init(&s->lock);
    g_cond_init(&s->ready);
    s->fd = -1;
    s->cursor = cursor;
    s->restore = g_strdup(token);
    sy_ui(request, s);
    g_mutex_lock(&s->lock);
    while (!s->done)
        g_cond_wait(&s->ready, &s->lock);
    g_mutex_unlock(&s->lock);
    if (s->failure || !connect_stream(s)) {
        g_strlcpy(msg, s->failure ? s->failure : "PipeWire 连接失败", len);
        sy_cast_close(s);
        return NULL;
    }
    area[0] = s->x;
    area[1] = s->y;
    area[2] = s->logical_w;
    area[3] = s->logical_h;
    if (s->restore)
        g_strlcpy(updated, s->restore, max);
    return s;
}
bool sy_cast_active(Cast *s, bool active) {
    pw_thread_loop_lock(s->loop);
    s->pending = false;
    bool ok = pw_stream_set_active(s->stream, active) >= 0;
    pw_thread_loop_unlock(s->loop);
    return ok;
}
int sy_cast_read(Cast *s, Frame *out, int ms) {
    pw_thread_loop_lock(s->loop);
    struct timespec until;
    pw_thread_loop_get_time(s->loop, &until, (int64_t)ms * 1000000);
    while (!s->pending && !s->failed) {
        if (pw_thread_loop_timed_wait_full(s->loop, &until) < 0)
            break;
    }
    int result = s->failed ? -1 : 0;
    if (!s->failed && s->pending) {
        uint8_t *old = s->front;
        size_t size = s->cap_front;
        s->front = s->back;
        s->cap_front = s->cap_back;
        s->back = old;
        s->cap_back = size;
        *out = s->latest;
        out->bytes = s->front;
        result = 1;
        s->pending = false;
    }
    pw_thread_loop_unlock(s->loop);
    return result;
}

// One independent nonblocking PulseAudio input per enabled track. Both
// PulseAudio and PipeWire's Pulse server support the default sink monitor.
typedef struct {
    pa_mainloop *loop;
    pa_context *context;
    pa_stream *stream;
    const float *chunk;
    size_t remaining, offset;
} Audio;

void shunying_audio_close(Audio *a) {
    if (a->stream) {
        pa_stream_disconnect(a->stream);
        pa_stream_unref(a->stream);
    }
    if (a->context) {
        pa_context_disconnect(a->context);
        pa_context_unref(a->context);
    }
    if (a->loop)
        pa_mainloop_free(a->loop);
    g_free(a);
}
static bool connect_audio(Audio *a, bool mic) {
    a->loop = pa_mainloop_new();
    if (!a->loop)
        return false;
    a->context = pa_context_new(pa_mainloop_get_api(a->loop), "Shunying");
    if (!a->context || pa_context_connect(a->context, NULL, PA_CONTEXT_NOAUTOSPAWN, NULL) < 0)
        return false;
    gint64 deadline = g_get_monotonic_time() + 4000000;
    while (g_get_monotonic_time() < deadline) {
        if (pa_mainloop_iterate(a->loop, 0, NULL) < 0)
            return false;
        pa_context_state_t status = pa_context_get_state(a->context);
        if (!PA_CONTEXT_IS_GOOD(status))
            return false;
        if (status == PA_CONTEXT_READY && !a->stream) {
            pa_sample_spec spec = {PA_SAMPLE_FLOAT32NE, 48000, mic ? 1 : 2};
            a->stream = pa_stream_new(a->context, mic ? "Microphone" : "System", &spec, NULL);
            pa_buffer_attr attr = {.maxlength = (uint32_t)-1, .fragsize = 480 * 4 * spec.channels};
            if (!a->stream || pa_stream_connect_record(a->stream, mic ? NULL : "@DEFAULT_MONITOR@", &attr,
                                                       PA_STREAM_ADJUST_LATENCY) < 0)
                return false;
        }
        if (a->stream) {
            pa_stream_state_t state = pa_stream_get_state(a->stream);
            if (!PA_STREAM_IS_GOOD(state))
                return false;
            if (state == PA_STREAM_READY)
                return true;
        }
        g_usleep(1000);
    }
    return false;
}
Audio *shunying_audio_open(bool mic) {
    Audio *a = g_new0(Audio, 1);
    if (connect_audio(a, mic))
        return a;
    shunying_audio_close(a);
    return NULL;
}
int shunying_audio_read(Audio *a, float *dst, int max) {
    for (int i = 0; i < 16; i++) {
        int r = pa_mainloop_iterate(a->loop, 0, NULL);
        if (r < 0)
            return -1;
        if (!r)
            break;
    }
    if (pa_stream_get_state(a->stream) != PA_STREAM_READY)
        return -1;
    size_t count = 0;
    while (count < (size_t)max) {
        if (!a->remaining) {
            size_t bytes = 0;
            const void *ptr = NULL;
            if (pa_stream_peek(a->stream, &ptr, &bytes) < 0)
                return -1;
            if (!bytes)
                break;
            if (bytes % sizeof(float))
                return -1;
            a->offset = 0;
            a->remaining = bytes / sizeof(float);
            a->chunk = ptr;
        }
        size_t n = MIN(a->remaining, (size_t)max - count);
        if (a->chunk)
            memcpy(dst + count, a->chunk + a->offset, n * sizeof(float));
        else
            memset(dst + count, 0, n * sizeof(float));
        a->offset += n;
        count += n;
        a->remaining -= n;
        if (!a->remaining)
            pa_stream_drop(a->stream);
    }
    return count;
}
