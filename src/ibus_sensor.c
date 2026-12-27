#include "ibus_sensor.h"

static uint16_t checksum(const uint8_t *b, size_t n) {
    uint16_t s = 0xFFFF;
    for (size_t i = 0; i < n; i++) s = (uint16_t)(s - b[i]);
    return s;
}

static bool valid(const uint8_t b[4]) {
    return b[0] == 0x04 && checksum(b, 2) == (uint16_t)(b[2] | b[3] << 8);
}

void ibus_sens_parser_init(ibus_sens_parser_t *p) {
    p->idx = 0;
}

bool ibus_sens_parser_feed(ibus_sens_parser_t *p, uint8_t byte, uint8_t req[4]) {
    if (p->idx == 0 && byte != 0x04) return false;
    p->buf[p->idx++] = byte;
    if (p->idx < 4) return false;
    if (valid(p->buf)) {
        for (int i = 0; i < 4; i++) req[i] = p->buf[i];
        p->idx = 0;
        return true;
    }
    /* Bozuk: sonraki 0x04'ten yeniden başla. */
    uint8_t k = 1;
    while (k < 4 && p->buf[k] != 0x04) k++;
    uint8_t n = 0;
    for (uint8_t i = k; i < 4; i++) p->buf[n++] = p->buf[i];
    p->idx = n;
    return false;
}

static size_t finish(uint8_t *out, size_t n) {
    uint16_t c = checksum(out, n);
    out[n] = (uint8_t)c;
    out[n + 1] = (uint8_t)(c >> 8);
    return n + 2;
}

size_t ibus_sens_reply(const uint8_t req[4], const ibus_sensor_t *sensors, uint8_t n, uint8_t out[6]) {
    uint8_t cmd = req[1] & 0xF0, addr = req[1] & 0x0F;
    if (addr == 0 || addr > n) return 0;
    const ibus_sensor_t *s = &sensors[addr - 1];
    switch (cmd) {
    case IBUS_CMD_DISCOVER:
        for (int i = 0; i < 4; i++) out[i] = req[i];
        return 4;
    case IBUS_CMD_TYPE:
        out[0] = 0x06; out[1] = req[1]; out[2] = s->type; out[3] = 0x02;
        return finish(out, 4);
    case IBUS_CMD_MEASURE:
        out[0] = 0x06; out[1] = req[1]; out[2] = (uint8_t)s->value; out[3] = (uint8_t)(s->value >> 8);
        return finish(out, 4);
    default:
        return 0;
    }
}

uint16_t ibus_temp_value(int16_t deci_c) {
    int32_t v = deci_c + 400;
    if (v < 0) v = 0;
    return (uint16_t)v;
}

uint16_t ibus_extv_value(uint32_t mv) {
    return (uint16_t)((mv + 5) / 10);
}
