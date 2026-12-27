#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include "check.h"
#include "ibus.h"

/* Test yardımcısı: 14 kanallık iBUS servo paketi (0x20 0x40, kanallar LE, sağlama toplamı). */
static void encode(const uint16_t us[IBUS_NUM_CH], uint8_t out[IBUS_FRAME_LEN]) {
    out[0] = 0x20;
    out[1] = 0x40;
    for (int i = 0; i < IBUS_NUM_CH; i++) {
        out[2 + 2 * i] = (uint8_t)us[i];
        out[3 + 2 * i] = (uint8_t)(us[i] >> 8);
    }
    uint16_t sum = 0xFFFF;
    for (int i = 0; i < IBUS_FRAME_LEN - 2; i++) sum -= out[i];
    out[30] = (uint8_t)sum;
    out[31] = (uint8_t)(sum >> 8);
}

static void fill(uint16_t us[IBUS_NUM_CH], uint16_t v) { for (int i = 0; i < IBUS_NUM_CH; i++) us[i] = v; }

static void test_us_to_sbus_raw(void) {
    CHECK_EQ(ibus_us_to_raw(1000), 172);
    CHECK_EQ(ibus_us_to_raw(1500), 992);
    CHECK_EQ(ibus_us_to_raw(2000), 1811);
    CHECK_EQ(ibus_us_to_raw(900), 172);   /* genişletilmiş uçlar kırpılır */
    CHECK_EQ(ibus_us_to_raw(2100), 1811);
}

static void test_decode_maps_channels(void) {
    uint16_t us[IBUS_NUM_CH]; uint8_t buf[IBUS_FRAME_LEN]; sbus_frame_t f;
    fill(us, 1500);
    us[0] = 1000; us[2] = 2000; us[13] = 1250;
    encode(us, buf);
    CHECK(ibus_decode(buf, &f));
    CHECK_EQ(f.ch[0], 172);
    CHECK_EQ(f.ch[1], 992);
    CHECK_EQ(f.ch[2], 1811);
    CHECK_EQ(f.ch[13], ibus_us_to_raw(1250));
    CHECK_EQ(f.ch[14], 992); /* iBUS'ta olmayan K15-K16 ortada */
    CHECK_EQ(f.ch[15], 992);
    CHECK(!f.failsafe);
    CHECK(!f.frame_lost);
}

static void test_decode_rejects_bad_checksum_and_header(void) {
    uint16_t us[IBUS_NUM_CH]; uint8_t buf[IBUS_FRAME_LEN]; sbus_frame_t f;
    fill(us, 1500);
    encode(us, buf);
    buf[5] ^= 1;
    CHECK(!ibus_decode(buf, &f));
    encode(us, buf);
    buf[1] = 0x41;
    CHECK(!ibus_decode(buf, &f));
}

static int feed_all(ibus_parser_t *p, const uint8_t *b, int n, sbus_frame_t *f) {
    int frames = 0;
    for (int i = 0; i < n; i++) frames += ibus_parser_feed(p, b[i], f);
    return frames;
}

static void test_parser_syncs_after_garbage(void) {
    uint16_t us[IBUS_NUM_CH]; uint8_t buf[IBUS_FRAME_LEN]; sbus_frame_t f;
    fill(us, 1600);
    encode(us, buf);
    ibus_parser_t p; ibus_parser_init(&p);
    const uint8_t junk[] = {0x00, 0x20, 0x13, 0x40, 0xFF, 0x20};
    CHECK_EQ(feed_all(&p, junk, sizeof junk, &f), 0);
    CHECK_EQ(feed_all(&p, buf, IBUS_FRAME_LEN, &f), 1);
    CHECK_EQ(f.ch[0], ibus_us_to_raw(1600));
}

static void test_parser_two_frames_back_to_back(void) {
    uint16_t us[IBUS_NUM_CH]; uint8_t buf[2 * IBUS_FRAME_LEN]; sbus_frame_t f;
    fill(us, 1100); encode(us, buf);
    fill(us, 1900); encode(us, buf + IBUS_FRAME_LEN);
    ibus_parser_t p; ibus_parser_init(&p);
    CHECK_EQ(feed_all(&p, buf, sizeof buf, &f), 2);
    CHECK_EQ(f.ch[5], ibus_us_to_raw(1900));
}

static void test_parser_recovers_from_cut_frame(void) {
    uint16_t us[IBUS_NUM_CH]; uint8_t buf[IBUS_FRAME_LEN]; sbus_frame_t f;
    fill(us, 1700); encode(us, buf);
    ibus_parser_t p; ibus_parser_init(&p);
    CHECK_EQ(feed_all(&p, buf, 12, &f), 0);              /* yarım paket */
    CHECK_EQ(feed_all(&p, buf, IBUS_FRAME_LEN, &f), 0);  /* sağlama tutmaz: atılır */
    CHECK_EQ(feed_all(&p, buf, IBUS_FRAME_LEN, &f), 1);  /* sonraki sağlam paket okunur */
}

int main(void) {
    RUN(test_us_to_sbus_raw);
    RUN(test_decode_maps_channels);
    RUN(test_decode_rejects_bad_checksum_and_header);
    RUN(test_parser_syncs_after_garbage);
    RUN(test_parser_two_frames_back_to_back);
    RUN(test_parser_recovers_from_cut_frame);
    return TEST_RESULT();
}
