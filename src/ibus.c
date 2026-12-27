#include "ibus.h"

#define RAW_MIN 172
#define RAW_MAX 1811
#define RAW_MID 992

uint16_t ibus_us_to_raw(uint16_t us) {
    if (us < 1000) us = 1000;
    if (us > 2000) us = 2000;
    return (uint16_t)(RAW_MIN + ((uint32_t)(us - 1000) * (RAW_MAX - RAW_MIN) + 500) / 1000);
}

bool ibus_decode(const uint8_t buf[IBUS_FRAME_LEN], sbus_frame_t *out) {
    if (buf[0] != 0x20 || buf[1] != 0x40) return false;
    uint16_t sum = 0xFFFF;
    for (int i = 0; i < IBUS_FRAME_LEN - 2; i++) sum = (uint16_t)(sum - buf[i]);
    if (sum != (uint16_t)(buf[30] | buf[31] << 8)) return false;
    for (int i = 0; i < IBUS_NUM_CH; i++) {
        out->ch[i] = ibus_us_to_raw((uint16_t)(buf[2 + 2 * i] | buf[3 + 2 * i] << 8));
    }
    for (int i = IBUS_NUM_CH; i < SBUS_NUM_CH; i++) out->ch[i] = RAW_MID;
    out->frame_lost = false;
    out->failsafe = false;
    return true;
}

void ibus_parser_init(ibus_parser_t *p) {
    p->idx = 0;
}

bool ibus_parser_feed(ibus_parser_t *p, uint8_t byte, sbus_frame_t *out) {
    /* Başlık: 0x20 sonra 0x40. İkinci bayt tutmazsa bu bayt yeni bir başlığın ilki olabilir. */
    if (p->idx == 0) {
        if (byte == 0x20) p->buf[p->idx++] = byte;
        return false;
    }
    if (p->idx == 1) {
        if (byte == 0x40) {
            p->buf[p->idx++] = byte;
        } else {
            p->idx = byte == 0x20 ? 1 : 0;
        }
        return false;
    }
    p->buf[p->idx++] = byte;
    if (p->idx < IBUS_FRAME_LEN) return false;
    p->idx = 0;
    return ibus_decode(p->buf, out);
}
