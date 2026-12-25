#include "frame.h"
#include <string.h>
#include "cobs.h"
#include "crc.h"

size_t frame_encode(uint8_t type, uint8_t seq, const uint8_t *payload, size_t len,
                    uint8_t *out, size_t cap) {
    if (len > FRAME_MAX_PAYLOAD) return 0;
    uint8_t raw[FRAME_MAX_RAW];
    uint8_t enc[FRAME_MAX_COBS];
    raw[0] = type;
    raw[1] = seq;
    if (len) memcpy(raw + 2, payload, len);
    uint16_t crc = crc16_ccitt(raw, len + 2);
    raw[len + 2] = (uint8_t)(crc & 0xFF);
    raw[len + 3] = (uint8_t)(crc >> 8);
    size_t n = cobs_encode(raw, len + 4, enc);
    if (n + 1 > cap) return 0;
    memcpy(out, enc, n);
    out[n] = 0x00;
    return n + 1;
}

void frame_rx_init(frame_rx_t *r) {
    r->len = 0;
    r->overflow = false;
    r->errors = 0;
}

uint16_t frame_rx_errors(const frame_rx_t *r) { return r->errors; }

/* COBS-decode in[0..n) into out. Returns decoded length, or -1 if malformed. */
static int cobs_decode(const uint8_t *in, size_t n, uint8_t *out, size_t cap) {
    size_t i = 0, w = 0;
    while (i < n) {
        uint8_t code = in[i++];
        size_t run = (size_t)code - 1;
        if (i + run > n || w + run > cap) return -1;
        memcpy(out + w, in + i, run);
        w += run;
        i += run;
        if (code != 0xFF && i < n) {
            if (w >= cap) return -1;
            out[w++] = 0;
        }
    }
    return (int)w;
}

bool frame_rx_feed(frame_rx_t *r, uint8_t b, frame_t *out) {
    if (b != 0x00) {
        if (r->len < FRAME_MAX_COBS) {
            r->buf[r->len++] = b;
        } else {
            r->overflow = true;
        }
        return false;
    }

    /* Terminator: try to decode what was collected. */
    size_t n = r->len;
    bool overflow = r->overflow;
    r->len = 0;
    r->overflow = false;
    if (n == 0 && !overflow) return false;  /* empty frame: idle / resync, not an error */

    uint8_t raw[FRAME_MAX_RAW];
    int rn = overflow ? -1 : cobs_decode(r->buf, n, raw, sizeof raw);
    if (rn < FRAME_MIN_RAW) {
        r->errors++;
        return false;
    }
    uint16_t want = (uint16_t)(raw[rn - 2] | (raw[rn - 1] << 8));
    if (crc16_ccitt(raw, (size_t)rn - 2) != want) {
        r->errors++;
        return false;
    }
    out->type = raw[0];
    out->seq = raw[1];
    out->len = (uint16_t)(rn - 4);
    memcpy(out->payload, raw + 2, out->len);
    return true;
}
