#include <stdint.h>
#include <string.h>
#include "check.h"
#include "crc.h"
#include "params.h"
#include "store.h"

static uint8_t sec[2][STORE_SECTOR_SIZE];

static void blank(void) { memset(sec, 0xFF, sizeof sec); }

static void put(int i, const settings_t *s, uint32_t seq) {
    uint8_t tmp[STORE_SECTOR_SIZE];
    size_t n = store_serialize(s, seq, tmp, sizeof tmp);
    CHECK(n > 0);
    memset(sec[i], 0xFF, STORE_SECTOR_SIZE);
    memcpy(sec[i], tmp, n);
}

static store_result_t load(settings_t *o, uint8_t *act, uint32_t *seq) {
    return store_load(sec[0], sec[1], o, act, seq);
}

/* Elle kayıt: (id,value) çiftleri, geçerli CRC. */
static void put_pairs(int i, uint32_t seq, uint16_t version, const uint16_t *ids, const int32_t *vals, int n) {
    uint8_t *p = sec[i];
    memset(p, 0xFF, STORE_SECTOR_SIZE);
    uint32_t magic = 0x54534352u;
    memcpy(p, &magic, 4);
    memcpy(p + 4, &version, 2);
    uint16_t len = (uint16_t)(n * 6);
    memcpy(p + 6, &len, 2);
    memcpy(p + 8, &seq, 4);
    for (int k = 0; k < n; k++) {
        memcpy(p + 12 + k * 6, &ids[k], 2);
        memcpy(p + 14 + k * 6, &vals[k], 4);
    }
    uint32_t crc = crc32_ieee(p, 12 + len);
    memcpy(p + 12 + len, &crc, 4);
}

static void test_load_empty_gives_defaults(void) {
    blank();
    settings_t s, d; settings_defaults(&d);
    uint8_t act = 9; uint32_t seq = 9;
    CHECK_EQ(load(&s, &act, &seq), STORE_DEFAULTS_EMPTY);
    CHECK(memcmp(&s, &d, sizeof s) == 0);
    CHECK_EQ(1 - act, 0);
    CHECK_EQ(seq + 1, 1);
}

static void test_roundtrip(void) {
    blank();
    settings_t a; settings_defaults(&a);
    CHECK_EQ(param_set(&a, 10, -123), PARAM_OK);
    CHECK_EQ(param_set(&a, 72, 0x123456), PARAM_OK);
    CHECK_EQ(param_set(&a, 131, 2), PARAM_OK);
    put(0, &a, 5);
    settings_t b; uint8_t act; uint32_t seq;
    CHECK_EQ(load(&b, &act, &seq), STORE_LOADED);
    CHECK_EQ(act, 0);
    CHECK_EQ(seq, 5);
    for (uint16_t i = 0; i < param_count(); i++) {
        param_desc_t d; param_desc(i, &d);
        int32_t x, y;
        CHECK(param_get(&a, d.id, &x)); CHECK(param_get(&b, d.id, &y));
        CHECK_EQ(x, y);
    }
}

static void test_picks_higher_sequence(void) {
    blank();
    settings_t a, b, o; settings_defaults(&a); settings_defaults(&b);
    param_set(&a, 10, 11); param_set(&b, 10, 22);
    uint8_t act; uint32_t seq; int32_t v;
    put(0, &a, 7); put(1, &b, 8);
    CHECK_EQ(load(&o, &act, &seq), STORE_LOADED);
    CHECK_EQ(act, 1); CHECK_EQ(seq, 8);
    param_get(&o, 10, &v); CHECK_EQ(v, 22);
    put(0, &a, 9);
    CHECK_EQ(load(&o, &act, &seq), STORE_LOADED);
    CHECK_EQ(act, 0); CHECK_EQ(seq, 9);
    param_get(&o, 10, &v); CHECK_EQ(v, 11);
}

static void test_sequence_wraps_compare(void) {
    blank();
    settings_t a, b, o; settings_defaults(&a); settings_defaults(&b);
    param_set(&a, 10, 11); param_set(&b, 10, 22);
    put(0, &a, 0xFFFFFFFFu); put(1, &b, 0);
    uint8_t act; uint32_t seq; int32_t v;
    CHECK_EQ(load(&o, &act, &seq), STORE_LOADED);
    CHECK_EQ(act, 1); CHECK_EQ(seq, 0);
    param_get(&o, 10, &v); CHECK_EQ(v, 22);
}

static void test_load_falls_back_on_torn_record(void) {
    blank();
    settings_t a, b, o; settings_defaults(&a); settings_defaults(&b);
    param_set(&a, 10, 11); param_set(&b, 10, 22);
    put(0, &a, 3); put(1, &b, 4);
    size_t n = store_serialize(&b, 4, sec[1], STORE_SECTOR_SIZE);
    (void)n;
    /* Kaydın son 10 baytı silinmemiş (0xFF) hale gelir: CRC bölgesi + son çift. */
    size_t end = 12 + (size_t)param_count() * 6 + 4;
    memset(sec[1] + end - 10, 0xFF, 10);
    uint8_t act; uint32_t seq; int32_t v;
    CHECK_EQ(load(&o, &act, &seq), STORE_LOADED);
    CHECK_EQ(act, 0); CHECK_EQ(seq, 3);
    param_get(&o, 10, &v); CHECK_EQ(v, 11);
}

static void test_bad_crc_ignored(void) {
    blank();
    settings_t a, o; settings_defaults(&a);
    param_set(&a, 10, 11);
    put(0, &a, 3);
    sec[0][20] ^= 0x01;
    uint8_t act; uint32_t seq;
    CHECK_EQ(load(&o, &act, &seq), STORE_DEFAULTS_INVALID);
}

static void test_unknown_id_skipped(void) {
    blank();
    uint16_t ids[2] = { 999, 10 };
    int32_t vals[2] = { 5, 77 };
    put_pairs(0, 1, 1, ids, vals, 2);
    settings_t o; uint8_t act; uint32_t seq; int32_t v;
    CHECK_EQ(load(&o, &act, &seq), STORE_LOADED);
    param_get(&o, 10, &v); CHECK_EQ(v, 77);
}

static void test_missing_param_gets_default(void) {
    blank();
    uint16_t ids[1] = { 10 };
    int32_t vals[1] = { -50 };
    put_pairs(1, 2, 1, ids, vals, 1);
    settings_t o, d; settings_defaults(&d);
    uint8_t act; uint32_t seq; int32_t v, dv;
    CHECK_EQ(load(&o, &act, &seq), STORE_LOADED);
    CHECK_EQ(act, 1);
    param_get(&o, 10, &v); CHECK_EQ(v, -50);
    param_get(&o, 11, &v); param_get(&d, 11, &dv); CHECK_EQ(v, dv);
    param_get(&o, 131, &v); param_get(&d, 131, &dv); CHECK_EQ(v, dv);
}

static void test_unknown_format_version_rejected(void) {
    blank();
    uint16_t ids[1] = { 10 };
    int32_t vals[1] = { 1 };
    put_pairs(0, 1, 2, ids, vals, 1);
    settings_t o; uint8_t act; uint32_t seq;
    CHECK_EQ(load(&o, &act, &seq), STORE_DEFAULTS_INVALID);
}

static void test_invalid_combo_record_rejected(void) {
    blank();
    uint16_t ids[2] = { 11, 12 };
    int32_t vals[2] = { 1900, 1800 };
    put_pairs(0, 1, 1, ids, vals, 2);
    settings_t o, d; settings_defaults(&d);
    uint8_t act; uint32_t seq;
    CHECK_EQ(load(&o, &act, &seq), STORE_DEFAULTS_INVALID);
    CHECK(memcmp(&o, &d, sizeof o) == 0);
}

static void test_out_of_range_record_rejected(void) {
    blank();
    uint16_t ids[1] = { 70 };
    int32_t vals[1] = { 101 };
    put_pairs(0, 1, 1, ids, vals, 1);
    settings_t o; uint8_t act; uint32_t seq;
    CHECK_EQ(load(&o, &act, &seq), STORE_DEFAULTS_INVALID);
}

static void test_invalid_newer_falls_back_to_older(void) {
    blank();
    settings_t a, o; settings_defaults(&a);
    param_set(&a, 10, 11);
    put(0, &a, 3);
    uint16_t ids[2] = { 11, 12 };
    int32_t vals[2] = { 1900, 1800 };
    put_pairs(1, 4, 1, ids, vals, 2);
    uint8_t act; uint32_t seq; int32_t v;
    CHECK_EQ(load(&o, &act, &seq), STORE_LOADED);
    CHECK_EQ(act, 0); CHECK_EQ(seq, 3);
    param_get(&o, 10, &v); CHECK_EQ(v, 11);
}

static void test_serialize_fits_sector(void) {
    settings_t s; settings_defaults(&s);
    uint8_t buf[STORE_SECTOR_SIZE];
    CHECK(83 * 6 + 16 <= STORE_SECTOR_SIZE);
    size_t n = store_serialize(&s, 1, buf, sizeof buf);
    CHECK(n > 0 && n <= STORE_SECTOR_SIZE);
    CHECK_EQ(n % 256, 0);
    CHECK_EQ(n, 768); /* 83 × 6 + 16 = 514 bayt → 3 sayfa */
    CHECK_EQ(buf[n - 1], 0xFF);
    CHECK_EQ(store_serialize(&s, 1, buf, 256), 0);
}

int main(void) {
    RUN(test_load_empty_gives_defaults);
    RUN(test_roundtrip);
    RUN(test_picks_higher_sequence);
    RUN(test_sequence_wraps_compare);
    RUN(test_load_falls_back_on_torn_record);
    RUN(test_bad_crc_ignored);
    RUN(test_unknown_id_skipped);
    RUN(test_missing_param_gets_default);
    RUN(test_unknown_format_version_rejected);
    RUN(test_invalid_combo_record_rejected);
    RUN(test_out_of_range_record_rejected);
    RUN(test_invalid_newer_falls_back_to_older);
    RUN(test_serialize_fits_sector);
    return TEST_RESULT();
}
