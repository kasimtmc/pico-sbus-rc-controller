#include "store.h"
#include <string.h>
#include "crc.h"
#include "params.h"

#define MAGIC 0x54534352u
#define FORMAT_VERSION 1u
#define HDR_SIZE 12u
#define PAIR_SIZE 6u
#define CRC_SIZE 4u

static uint16_t rd16(const uint8_t *p) { return (uint16_t)(p[0] | (p[1] << 8)); }
static uint32_t rd32(const uint8_t *p) {
    return (uint32_t)p[0] | ((uint32_t)p[1] << 8) | ((uint32_t)p[2] << 16) | ((uint32_t)p[3] << 24);
}
static void wr16(uint8_t *p, uint16_t v) { p[0] = (uint8_t)v; p[1] = (uint8_t)(v >> 8); }
static void wr32(uint8_t *p, uint32_t v) {
    p[0] = (uint8_t)v; p[1] = (uint8_t)(v >> 8); p[2] = (uint8_t)(v >> 16); p[3] = (uint8_t)(v >> 24);
}

typedef enum { SEC_BLANK, SEC_BAD, SEC_OK } sec_state_t;

static sec_state_t parse_sector(const uint8_t *sec, settings_t *out, uint32_t *seq) {
    uint32_t magic = rd32(sec);
    if (magic == 0xFFFFFFFFu) return SEC_BLANK;
    if (magic != MAGIC) return SEC_BAD;
    if (rd16(sec + 4) != FORMAT_VERSION) return SEC_BAD;
    uint32_t len = rd16(sec + 6);
    if (len % PAIR_SIZE != 0 || HDR_SIZE + len + CRC_SIZE > STORE_SECTOR_SIZE) return SEC_BAD;
    if (crc32_ieee(sec, HDR_SIZE + len) != rd32(sec + HDR_SIZE + len)) return SEC_BAD;
    *seq = rd32(sec + 8);

    settings_t s;
    settings_defaults(&s);
    for (uint32_t off = HDR_SIZE; off < HDR_SIZE + len; off += PAIR_SIZE) {
        param_err_t e = param_set_raw(&s, rd16(sec + off), (int32_t)rd32(sec + off + 2));
        if (e == PARAM_BAD_ID) continue;
        if (e != PARAM_OK) return SEC_BAD;
    }
    if (!settings_validate(&s)) return SEC_BAD;
    *out = s;
    return SEC_OK;
}

store_result_t store_load(const uint8_t *sec0, const uint8_t *sec1, settings_t *out,
                          uint8_t *active_sector, uint32_t *sequence) {
    const uint8_t *secs[2] = { sec0, sec1 };
    settings_t cand[2];
    uint32_t seq[2] = { 0, 0 };
    sec_state_t st[2];
    for (int i = 0; i < 2; i++) st[i] = parse_sector(secs[i], &cand[i], &seq[i]);

    int pick = -1;
    if (st[0] == SEC_OK && st[1] == SEC_OK) pick = ((int32_t)(seq[1] - seq[0]) > 0) ? 1 : 0;
    else if (st[0] == SEC_OK) pick = 0;
    else if (st[1] == SEC_OK) pick = 1;

    if (pick >= 0) {
        *out = cand[pick];
        *active_sector = (uint8_t)pick;
        *sequence = seq[pick];
        return STORE_LOADED;
    }
    settings_defaults(out);
    *active_sector = 1;
    *sequence = 0;
    return (st[0] == SEC_BLANK && st[1] == SEC_BLANK) ? STORE_DEFAULTS_EMPTY : STORE_DEFAULTS_INVALID;
}

size_t store_serialize(const settings_t *s, uint32_t sequence, uint8_t *buf, size_t cap) {
    uint16_t n = param_count();
    size_t len = (size_t)n * PAIR_SIZE;
    size_t total = HDR_SIZE + len + CRC_SIZE;
    size_t padded = (total + STORE_PAGE_SIZE - 1) / STORE_PAGE_SIZE * STORE_PAGE_SIZE;
    if (padded > cap || padded > STORE_SECTOR_SIZE) return 0;

    wr32(buf, MAGIC);
    wr16(buf + 4, FORMAT_VERSION);
    wr16(buf + 6, (uint16_t)len);
    wr32(buf + 8, sequence);
    size_t off = HDR_SIZE;
    for (uint16_t i = 0; i < n; i++) {
        param_desc_t d;
        int32_t v = 0;
        param_desc(i, &d);
        param_get(s, d.id, &v);
        wr16(buf + off, d.id);
        wr32(buf + off + 2, (uint32_t)v);
        off += PAIR_SIZE;
    }
    wr32(buf + off, crc32_ieee(buf, off));
    memset(buf + total, 0xFF, padded - total);
    return padded;
}
