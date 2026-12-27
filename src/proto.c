#include "proto.h"
#include <string.h>
#include "params.h"

enum {
    M_HELLO = 0x01, M_PARAM_DESC_GET = 0x10, M_PARAM_GET = 0x11, M_PARAM_SET = 0x12, M_SAVE = 0x13,
    M_RESET_DEFAULTS = 0x14, M_TELEMETRY_RATE = 0x15, M_CONFIG_ENTER = 0x16, M_CONFIG_EXIT = 0x17,
    M_PING = 0x18, M_REBOOT = 0x20, M_REBOOT_BOOTSEL = 0x21,
    M_DEVICE_INFO = 0x81, M_STATUS = 0x82, M_PARAM_DESC = 0x90, M_PARAM_VALUE = 0x91,
    M_ACK = 0xF0, M_NACK = 0xF1
};
enum {
    N_UNKNOWN_MSG = 1, N_BAD_LEN = 2, N_BAD_ID = 3, N_ARMED = 6, N_NOT_IN_CONFIG = 7, N_FLASH_FAIL = 8,
    N_OUT_OF_RANGE = 4
};
#define MAX_TEXT 100 /* keeps DEVICE_INFO well under the 512-byte payload limit */

/* ---- tx queue ---- */

size_t proto_txq_free(const proto_txq_t *q) {
    return (size_t)((q->tail - q->head - 1) & (PROTO_TXQ_SIZE - 1));
}

size_t proto_txq_pop(proto_txq_t *q, uint8_t *out, size_t max) {
    size_t n = 0;
    while (n < max && q->tail != q->head) {
        out[n++] = q->buf[q->tail];
        q->tail = (uint16_t)((q->tail + 1) & (PROTO_TXQ_SIZE - 1));
    }
    return n;
}

/* All-or-nothing: a frame that does not fit is dropped, the queue stays consistent. */
static bool txq_put(proto_txq_t *q, const uint8_t *d, size_t n) {
    if (n > proto_txq_free(q)) return false;
    for (size_t i = 0; i < n; i++) {
        q->buf[q->head] = d[i];
        q->head = (uint16_t)((q->head + 1) & (PROTO_TXQ_SIZE - 1));
    }
    return true;
}

static void send_frame(proto_t *p, uint8_t type, uint8_t seq, const uint8_t *pl, size_t len) {
    uint8_t tmp[FRAME_MAX_COBS + 1];
    size_t n = frame_encode(type, seq, pl, len, tmp, sizeof tmp);
    if (n) txq_put(&p->tx, tmp, n);
}
static void send_ack(proto_t *p, uint8_t seq) { send_frame(p, M_ACK, seq, NULL, 0); }
static void send_nack(proto_t *p, uint8_t seq, uint8_t code) { send_frame(p, M_NACK, seq, &code, 1); }

/* ---- little-endian writers ---- */

static size_t put16(uint8_t *b, size_t i, uint16_t v) {
    b[i] = (uint8_t)v; b[i + 1] = (uint8_t)(v >> 8);
    return i + 2;
}
static size_t put32(uint8_t *b, size_t i, uint32_t v) {
    for (int k = 0; k < 4; k++) b[i + k] = (uint8_t)(v >> (8 * k));
    return i + 4;
}
static size_t put_str(uint8_t *b, size_t i, const char *s) {
    size_t n = s ? strlen(s) : 0;
    if (n > MAX_TEXT) n = MAX_TEXT;
    b[i++] = (uint8_t)n;
    if (n) memcpy(b + i, s, n);
    return i + n;
}
static uint16_t get16(const uint8_t *b) { return (uint16_t)(b[0] | b[1] << 8); }
static int32_t get32(const uint8_t *b) {
    return (int32_t)((uint32_t)b[0] | (uint32_t)b[1] << 8 | (uint32_t)b[2] << 16 | (uint32_t)b[3] << 24);
}

/* ---- API ---- */

void proto_init(proto_t *p, settings_t *cfg, const char *fw_version, const char *board,
                uint8_t reset_reason, bool defaults_loaded) {
    memset(p, 0, sizeof *p);
    p->cfg = cfg;
    p->fw_version = fw_version;
    p->board = board;
    p->reset_reason = reset_reason;
    p->defaults_loaded = defaults_loaded;
    p->session_rate_hz = -1;
    p->pending = PROTO_ACT_NONE;
}

static void send_param_value(proto_t *p, uint8_t seq, uint16_t id) {
    int32_t v = 0;
    uint8_t b[6];
    if (!param_get(p->cfg, id, &v)) { send_nack(p, seq, N_BAD_ID); return; }
    put16(b, 0, id);
    put32(b, 2, (uint32_t)v);
    send_frame(p, M_PARAM_VALUE, seq, b, 6);
}

static void send_device_info(proto_t *p, uint8_t seq) {
    uint8_t b[10 + 1 + MAX_TEXT + 1 + MAX_TEXT];
    size_t i = 0;
    b[i++] = 1; b[i++] = 0;
    i = put16(b, i, param_count());
    i = put32(b, i, 0);
    b[i++] = p->reset_reason;
    i = put_str(b, i, p->fw_version);
    i = put_str(b, i, p->board);
    send_frame(p, M_DEVICE_INFO, seq, b, i);
}

static void send_param_desc(proto_t *p, uint8_t seq, uint16_t index) {
    param_desc_t d;
    if (!param_desc(index, &d)) { send_nack(p, seq, N_BAD_ID); return; }
    uint8_t b[2 + 1 + 12 + 1 + MAX_TEXT];
    size_t i = put16(b, 0, d.id);
    b[i++] = (uint8_t)d.type;
    i = put32(b, i, (uint32_t)d.min);
    i = put32(b, i, (uint32_t)d.max);
    i = put32(b, i, (uint32_t)d.def);
    i = put_str(b, i, d.name);
    send_frame(p, M_PARAM_DESC, seq, b, i);
}

static bool needs_len(proto_t *p, const frame_t *f, uint16_t want) {
    if (f->len == want) return true;
    send_nack(p, f->seq, N_BAD_LEN);
    return false;
}

proto_action_t proto_handle(proto_t *p, const frame_t *f, uint32_t now_ms, bool armed,
                            uint16_t throttle_us) {
    p->last_rx_ms = now_ms;
    const uint8_t *pl = f->payload;
    uint8_t seq = f->seq;

    switch (f->type) {
    case M_HELLO:
        if (needs_len(p, f, 0)) send_device_info(p, seq);
        break;
    case M_PING:
        if (needs_len(p, f, 0)) send_ack(p, seq);
        break;
    case M_PARAM_DESC_GET:
        if (needs_len(p, f, 2)) send_param_desc(p, seq, get16(pl));
        break;
    case M_PARAM_GET:
        if (needs_len(p, f, 2)) send_param_value(p, seq, get16(pl));
        break;
    case M_TELEMETRY_RATE:
        if (!needs_len(p, f, 1)) break;
        if (pl[0] > 50) { send_nack(p, seq, N_OUT_OF_RANGE); break; }
        p->session_rate_hz = pl[0];
        send_ack(p, seq);
        break;
    case M_CONFIG_ENTER: {
        if (!needs_len(p, f, 0)) break;
        int dev = (int)throttle_us - 1500;
        if (dev < 0) dev = -dev;
        if (armed && dev > (int)p->cfg->arm_deadband_us) { send_nack(p, seq, N_ARMED); break; }
        p->config_mode = true;
        send_ack(p, seq);
        break;
    }
    case M_CONFIG_EXIT:
        if (!needs_len(p, f, 0)) break;
        p->config_mode = false;
        send_ack(p, seq);
        break;
    case M_PARAM_SET:
        if (!needs_len(p, f, 6)) break;
        if (!p->config_mode) { send_nack(p, seq, N_NOT_IN_CONFIG); break; }
        {
            uint16_t id = get16(pl);
            param_err_t e = param_set(p->cfg, id, get32(pl + 2));
            if (e != PARAM_OK) { send_nack(p, seq, (uint8_t)e); break; }
            p->unsaved = true;
            send_param_value(p, seq, id);
        }
        break;
    case M_SAVE:
        if (!needs_len(p, f, 0)) break;
        if (!p->config_mode) { send_nack(p, seq, N_NOT_IN_CONFIG); break; }
        p->pending = PROTO_ACT_SAVE;
        p->pending_seq = seq;
        return PROTO_ACT_SAVE; /* reply comes from proto_action_done */
    case M_RESET_DEFAULTS:
        if (!needs_len(p, f, 0)) break;
        if (!p->config_mode) { send_nack(p, seq, N_NOT_IN_CONFIG); break; }
        settings_defaults(p->cfg);
        p->unsaved = true;
        send_ack(p, seq);
        break;
    case M_REBOOT:
    case M_REBOOT_BOOTSEL:
        if (!needs_len(p, f, 0)) break;
        if (!p->config_mode) { send_nack(p, seq, N_NOT_IN_CONFIG); break; }
        p->pending = f->type == M_REBOOT ? PROTO_ACT_REBOOT : PROTO_ACT_BOOTSEL;
        p->pending_seq = seq;
        send_ack(p, seq); /* queued before the action; caller drains, waits, then acts */
        return p->pending;
    default:
        send_nack(p, seq, N_UNKNOWN_MSG);
        break;
    }
    return PROTO_ACT_NONE;
}

void proto_action_done(proto_t *p, bool ok) {
    if (p->pending != PROTO_ACT_SAVE) { p->pending = PROTO_ACT_NONE; return; }
    p->pending = PROTO_ACT_NONE;
    if (ok) {
        p->unsaved = false;
        p->defaults_loaded = false;
        send_ack(p, p->pending_seq);
    } else {
        send_nack(p, p->pending_seq, N_FLASH_FAIL);
    }
}

static void send_status(proto_t *p, uint32_t now_ms, const proto_status_in_t *st) {
    uint8_t b[PROTO_STATUS_LEN];
    memset(b, 0, sizeof b);
    const control_out_t *o = st ? st->out : NULL;
    size_t i = put32(b, 0, now_ms);
    b[i++] = o ? (uint8_t)o->link : 0;
    uint8_t flags = 0;
    if (st && st->armed) flags |= 1u << 0;
    if (p->config_mode) flags |= 1u << 1;
    if (o && o->headlights) flags |= 1u << 2;
    if (o && o->braking) flags |= 1u << 3;
    if (p->defaults_loaded) flags |= 1u << 4;
    if (p->unsaved) flags |= 1u << 5;
    b[i++] = flags;
    b[i++] = o ? (uint8_t)o->turn : 0;
    for (int c = 0; c < SBUS_NUM_CH; c++) i = put16(b, i, st && st->frame ? st->frame->ch[c] : 0);
    i = put16(b, i, o ? o->steer_us : 0);
    i = put16(b, i, o ? o->throttle_us : 0);
    i = put16(b, i, o ? o->gimbal_us[0] : 0);
    i = put16(b, i, o ? o->gimbal_us[1] : 0);
    i = put16(b, i, st ? st->loop_max_us : 0);
    i = put16(b, i, st ? st->rx_crc_errors : 0);
    i = put32(b, i, st ? st->sbus_bytes : 0);
    i = put32(b, i, st ? st->sbus_errors : 0);
    i = put32(b, i, st ? st->sbus_frames : 0);
    b[i++] = st ? st->rx_status : 0;
    i = put16(b, i, st ? st->batt_mv : 0);
    i = put16(b, i, st ? (uint16_t)st->temp_dc : 0);
    send_frame(p, M_STATUS, 0, b, i);
}

void proto_tick(proto_t *p, uint32_t now_ms, bool usb_connected, const proto_status_in_t *st) {
    if (!usb_connected) {
        p->config_mode = false;
        p->session_rate_hz = -1;
        return;
    }
    if (p->config_mode && (uint32_t)(now_ms - p->last_rx_ms) > PROTO_CONFIG_TIMEOUT_MS)
        p->config_mode = false;

    int rate = p->session_rate_hz >= 0 ? p->session_rate_hz : p->cfg->telemetry_hz;
    if (rate <= 0) return;
    if ((int32_t)(now_ms - p->next_status_ms) < 0) return;
    uint32_t period = 1000u / (uint32_t)rate;
    p->next_status_ms += period;
    if ((int32_t)(now_ms - p->next_status_ms) >= 0) p->next_status_ms = now_ms + period; /* resync */
    if (proto_txq_free(&p->tx) >= PROTO_STATUS_MIN_FREE) send_status(p, now_ms, st);
}
