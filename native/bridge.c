// Adapter for libchiaki v1.10.1. Only opaque handles and fixed-size values
// cross the ABI. None of the incoming buffers outlive their callback.
#include <chiaki/discovery.h>
#include <chiaki/ffmpegdecoder.h>
#include <chiaki/opusdecoder.h>
#include <chiaki/session.h>
#include <libavutil/hwcontext.h>
#include <libavutil/imgutils.h>
#include <stdatomic.h>
#include <string.h>

typedef struct {
    uint8_t registration[16], morning[16];
} Credentials;

typedef struct {
    Credentials *output;
    bool ok;
} PairResult;

static void registered(ChiakiRegistEvent *event, void *user) {
    PairResult *r = user;
    if (event->type != CHIAKI_REGIST_EVENT_TYPE_FINISHED_SUCCESS) return;
    const ChiakiRegisteredHost *h = event->registered_host;
    memcpy(r->output->registration, h->rp_regist_key, 16);
    memcpy(r->output->morning, h->rp_key, 16);
    r->ok = true;
}

bool rp_register(const char *ip, const uint8_t account[8], uint32_t pin, Credentials *out) {
    ChiakiLog log = {0};
    ChiakiRegist job = {0};
    PairResult result = {.output = out};
    ChiakiRegistInfo info = {.host = ip, .target = CHIAKI_TARGET_PS4_10, .pin = pin};
    memcpy(info.psn_account_id, account, 8);
    if (chiaki_regist_start(&job, &log, &info, registered, &result)) return false;
    chiaki_regist_fini(&job); // joins the registration thread before returning
    return result.ok;
}

bool rp_wake(const char *ip, uint64_t id) {
    ChiakiLog log = {0};
    return chiaki_discovery_wakeup(&log, NULL, ip, id, false) == CHIAKI_ERR_SUCCESS;
}

typedef struct {
    ChiakiLog log;
    ChiakiFfmpegDecoder video;
    ChiakiOpusDecoder audio;
    ChiakiSession session;
    atomic_bool pending;
    bool started;
    void *user;
    void (*notify)(void *, int, int, int);
    void (*pcm)(void *, const int16_t *, size_t, uint32_t, uint32_t);
} Remote;

static void available(ChiakiFfmpegDecoder *decoder, void *user) {
    (void)decoder;
    atomic_store(&((Remote *)user)->pending, true);
}

static void samples(int16_t *data, size_t frames, void *user) {
    Remote *r = user;
    ChiakiAudioHeader *h = &r->audio.audio_header;
    r->pcm(r->user, data, frames * h->channels, h->channels, h->rate);
}

static void event(ChiakiEvent *ev, void *user) {
    Remote *r = user;
    switch (ev->type) {
    case CHIAKI_EVENT_CONNECTED: r->notify(r->user, 0, 0, 0); break;
    case CHIAKI_EVENT_LOGIN_PIN_REQUEST:
        r->notify(r->user, 1, ev->login_pin_request.pin_incorrect, 0); break;
    case CHIAKI_EVENT_RUMBLE:
        r->notify(r->user, 2, ev->rumble.left, ev->rumble.right); break;
    case CHIAKI_EVENT_QUIT:
        r->notify(r->user, 3, ev->quit.reason, chiaki_quit_reason_is_error(ev->quit.reason)); break;
    default: break;
    }
}

static void display(void *user, bool blocked) {
    Remote *r = user;
    r->notify(r->user, 4, blocked, 0);
}

Remote *rp_create(unsigned fps, bool vaapi, void *user,
                  void (*notify)(void *, int, int, int),
                  void (*pcm)(void *, const int16_t *, size_t, uint32_t, uint32_t)) {
    Remote *r = calloc(1, sizeof(*r));
    if (!r) return NULL;
    atomic_init(&r->pending, false);
    r->user = user;
    r->notify = notify;
    r->pcm = pcm;
    if (chiaki_ffmpeg_decoder_init(&r->video, &r->log, CHIAKI_CODEC_H264, fps,
            vaapi ? "vaapi" : NULL, NULL, available, r)) {
        free(r);
        return NULL;
    }
    chiaki_opus_decoder_init(&r->audio, &r->log);
    chiaki_opus_decoder_set_cb(&r->audio, NULL, samples, r);
    return r;
}

bool rp_connect(Remote *r, const char *ip, const Credentials *keys, int resolution, int fps) {
    if (r->started) return false;
    ChiakiConnectInfo ci = {.host = ip, .video_profile_auto_downgrade = true,
        .packet_loss_max = 0.05, .enable_idr_on_fec_failure = true};
    chiaki_connect_video_profile_preset(&ci.video_profile, resolution, fps);
    memcpy(ci.regist_key, keys->registration, sizeof(ci.regist_key));
    memcpy(ci.morning, keys->morning, sizeof(ci.morning));
    ChiakiSession *s = &r->session;
    if (chiaki_session_init(s, &ci, &r->log)) return false;
    ChiakiAudioSink sink;
    chiaki_opus_decoder_get_sink(&r->audio, &sink);
    chiaki_session_set_audio_sink(s, &sink);
    ChiakiCtrlDisplaySink ds = {.user = r, .cantdisplay_cb = display};
    chiaki_session_ctrl_set_display_sink(s, &ds);
    chiaki_session_set_video_sample_cb(s, chiaki_ffmpeg_decoder_video_sample_cb, &r->video);
    chiaki_session_set_event_cb(s, event, r);
    if (chiaki_session_start(s)) {
        chiaki_session_fini(s);
        return false;
    }
    r->started = true;
    return true;
}

void rp_destroy(Remote *r) {
    if (r->started) {
        chiaki_session_stop(&r->session);
        chiaki_session_join(&r->session);
        chiaki_session_fini(&r->session);
    }
    chiaki_opus_decoder_fini(&r->audio);
    chiaki_ffmpeg_decoder_fini(&r->video);
    free(r);
}

void rp_login(Remote *r, const uint8_t pin[4]) {
    if (r->started) chiaki_session_set_login_pin(&r->session, pin, 4);
}

void rp_input(Remote *r, uint32_t buttons, uint8_t l2, uint8_t r2, const int16_t axes[4]) {
    if (!r->started) return;
    ChiakiControllerState state;
    chiaki_controller_state_set_idle(&state);
    state.buttons = buttons;
    state.l2_state = l2; state.r2_state = r2;
    state.left_x = axes[0]; state.left_y = axes[1];
    state.right_x = axes[2]; state.right_y = axes[3];
    chiaki_session_set_controller_state(&r->session, &state);
}

// 0 = no new frame, 1 = IYUV, 2 = NV12. Copy tightly packed data only.
int rp_frame(Remote *r, uint8_t *pixels, int capacity, int *width, int *height) {
    if (!atomic_exchange(&r->pending, false)) return 0;
    int32_t lost;
    AVFrame *frame = chiaki_ffmpeg_decoder_pull_frame(&r->video, &lost).frame;
    if (!frame) return 0;
    int format = -1;
    if (frame->format == AV_PIX_FMT_VAAPI) {
        AVFrame *cpu = av_frame_alloc();
        if (!cpu || av_hwframe_transfer_data(cpu, frame, 0) < 0) {
            av_frame_free(&cpu);
            goto done;
        }
        av_frame_free(&frame);
        frame = cpu;
    }
    if (frame->format == AV_PIX_FMT_YUV420P || frame->format == AV_PIX_FMT_YUVJ420P)
        format = 1;
    else if (frame->format == AV_PIX_FMT_NV12) format = 2;
    if (format < 0) goto done;
    *width = frame->width;
    *height = frame->height;
    if (av_image_copy_to_buffer(pixels, capacity, (const uint8_t *const *)frame->data,
            frame->linesize, frame->format, *width, *height, 1) < 0) format = -1;
done:
    av_frame_free(&frame);
    return format;
}

// Exercise the very same H.264 and Opus callbacks without opening a network session.
bool rp_sample(Remote *r, uint8_t *padded_h264, size_t len) {
    if (r->started) return false;
    ChiakiAudioHeader header;
    chiaki_audio_header_set(&header, 2, 16, 48000, 960);
    ChiakiAudioSink sink;
    chiaki_opus_decoder_get_sink(&r->audio, &sink);
    sink.header_cb(&header, sink.user);
    uint8_t silence[] = {0xfc, 0xff, 0xfe};
    sink.frame_cb(silence, sizeof(silence), sink.user);
    return chiaki_ffmpeg_decoder_video_sample_cb(padded_h264, len, 0, false, &r->video);
}
