#include "sbus.h"
#include "config.h"

#define SBUS_HEADER 0x0F
#define SBUS_FLAG_FRAME_LOST 0x04
#define SBUS_FLAG_FAILSAFE 0x08

static bool footer_ok(uint8_t b) {
    return b == 0x00 || (b & 0x0F) == 0x04; /* 0x00: SBUS, xx04: SBUS2 */
}

bool sbus_decode(const uint8_t buf[SBUS_FRAME_LEN], sbus_frame_t *out) {
    if (buf[0] != SBUS_HEADER || !footer_ok(buf[24])) {
        return false;
    }
    uint32_t acc = 0;
    int bits = 0;
    int byte_i = 1;
    for (int ch = 0; ch < SBUS_NUM_CH; ch++) {
        while (bits < 11) {
            acc |= (uint32_t)buf[byte_i++] << bits;
            bits += 8;
        }
        out->ch[ch] = (uint16_t)(acc & 0x7FF);
        acc >>= 11;
        bits -= 11;
    }
    out->frame_lost = (buf[23] & SBUS_FLAG_FRAME_LOST) != 0;
    out->failsafe = (buf[23] & SBUS_FLAG_FAILSAFE) != 0;
    return true;
}

void sbus_parser_init(sbus_parser_t *p) {
    p->idx = 0;
    p->last_byte_us = 0;
    p->synced = false;
}

bool sbus_parser_feed(sbus_parser_t *p, uint8_t byte, uint32_t now_us, sbus_frame_t *out) {
    if ((uint32_t)(now_us - p->last_byte_us) > SBUS_GAP_US) {
        p->idx = 0;
        p->synced = true; /* paket arası boşluk: yeni paket burada başlar */
    }
    p->last_byte_us = now_us;

    if (p->idx == 0) {
        /* Başlık sadece bir boşluğun hemen ardından kabul edilir; böylece
         * veri içindeki 0x0F baytlarına kilitlenip sahte paket üretilmez. */
        if (!p->synced || byte != SBUS_HEADER) {
            p->synced = false;
            return false;
        }
        p->synced = false;
    }
    p->buf[p->idx++] = byte;
    if (p->idx < SBUS_FRAME_LEN) {
        return false;
    }
    p->idx = 0;
    return sbus_decode(p->buf, out);
}
