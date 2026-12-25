#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include "check.h"
#include "sbus.h"

/* Test helper: inverse of sbus_decode. */
static void encode(const uint16_t ch[16], uint8_t flags, uint8_t out[25]) {
    memset(out, 0, 25);
    out[0] = 0x0F;
    uint32_t bitpos = 0;
    for (int i = 0; i < 16; i++) {
        for (int b = 0; b < 11; b++) {
            if (ch[i] & (1u << b)) {
                out[1 + (bitpos >> 3)] |= (uint8_t)(1u << (bitpos & 7));
            }
            bitpos++;
        }
    }
    out[23] = flags;
    out[24] = 0x00;
}

static void fill(uint16_t ch[16], uint16_t v) { for (int i = 0; i < 16; i++) ch[i] = v; }

static void test_decode_all_center(void) {
    uint16_t ch[16]; uint8_t buf[25]; sbus_frame_t f;
    fill(ch, 992); encode(ch, 0, buf);
    CHECK(sbus_decode(buf, &f));
    for (int i = 0; i < 16; i++) CHECK_EQ(f.ch[i], 992);
    CHECK(!f.frame_lost);
    CHECK(!f.failsafe);
}

static void test_decode_distinct_values(void) {
    uint16_t ch[16]; uint8_t buf[25]; sbus_frame_t f;
    for (int i = 0; i < 16; i++) ch[i] = (uint16_t)(172 + i * 100);
    encode(ch, 0, buf);
    CHECK(sbus_decode(buf, &f));
    for (int i = 0; i < 16; i++) CHECK_EQ(f.ch[i], 172 + i * 100);
}

static void test_decode_flags(void) {
    uint16_t ch[16]; uint8_t buf[25]; sbus_frame_t f;
    fill(ch, 992);
    encode(ch, 0x04, buf);
    CHECK(sbus_decode(buf, &f));
    CHECK(f.frame_lost); CHECK(!f.failsafe);
    encode(ch, 0x08, buf);
    CHECK(sbus_decode(buf, &f));
    CHECK(f.failsafe); CHECK(!f.frame_lost);
}

static void test_decode_rejects_bad_header(void) {
    uint16_t ch[16]; uint8_t buf[25]; sbus_frame_t f;
    fill(ch, 992); encode(ch, 0, buf);
    buf[0] = 0x0E;
    CHECK(!sbus_decode(buf, &f));
}

static void test_decode_rejects_bad_footer(void) {
    uint16_t ch[16]; uint8_t buf[25]; sbus_frame_t f;
    fill(ch, 992); encode(ch, 0, buf);
    buf[24] = 0x55; CHECK(!sbus_decode(buf, &f));
    buf[24] = 0x04; CHECK(sbus_decode(buf, &f));
    buf[24] = 0x14; CHECK(sbus_decode(buf, &f));
}

static void test_parser_feeds_full_frame(void) {
    uint16_t ch[16]; uint8_t buf[25]; sbus_frame_t f; sbus_parser_t p;
    for (int i = 0; i < 16; i++) ch[i] = (uint16_t)(200 + i);
    encode(ch, 0, buf);
    sbus_parser_init(&p);
    uint32_t t = 10000;
    for (int i = 0; i < 25; i++) {
        bool got = sbus_parser_feed(&p, buf[i], t, &f);
        if (i < 24) CHECK(!got); else CHECK(got);
        t += 120;
    }
    CHECK_EQ(f.ch[15], 215);
}

static void test_parser_resyncs_after_garbage(void) {
    uint16_t ch[16]; uint8_t buf[25]; sbus_frame_t f; sbus_parser_t p;
    const uint8_t garbage[10] = {0x12, 0x0F, 0xFF, 0x00, 0x0F, 0x33, 0x44, 0x0F, 0x55, 0x66};
    for (int i = 0; i < 16; i++) ch[i] = (uint16_t)(1000 + i);
    encode(ch, 0, buf);
    sbus_parser_init(&p);
    uint32_t t = 5000;
    for (int i = 0; i < 10; i++) { CHECK(!sbus_parser_feed(&p, garbage[i], t, &f)); t += 120; }
    t += 3000;
    int frames = 0;
    for (int i = 0; i < 25; i++) {
        bool got = sbus_parser_feed(&p, buf[i], t, &f);
        if (got) { frames++; CHECK_EQ(i, 24); }
        t += 120;
    }
    CHECK_EQ(frames, 1);
    CHECK_EQ(f.ch[0], 1000);
    CHECK_EQ(f.ch[15], 1015);
}

static void test_parser_ignores_gapless_garbage(void) {
    sbus_frame_t f; sbus_parser_t p;
    sbus_parser_init(&p);
    uint32_t lcg = 12345u, t = 100; /* boşluk yok: senkron hiç kurulmaz */
    int frames = 0;
    for (int i = 0; i < 100000; i++) {
        lcg = lcg * 1103515245u + 12345u;
        if (sbus_parser_feed(&p, (uint8_t)(lcg >> 16), t, &f)) frames++;
        t += 120;
    }
    CHECK_EQ(frames, 0);
}

static void test_parser_requires_gap_before_each_frame(void) {
    uint16_t ch[16]; uint8_t buf[25]; sbus_frame_t f; sbus_parser_t p;
    fill(ch, 992); encode(ch, 0, buf);
    sbus_parser_init(&p);
    uint32_t t = 5000;
    int frames = 0;
    for (int i = 0; i < 25; i++) { if (sbus_parser_feed(&p, buf[i], t, &f)) frames++; t += 120; }
    /* ikinci paket boşluksuz hemen arkadan: reddedilmeli */
    for (int i = 0; i < 25; i++) { if (sbus_parser_feed(&p, buf[i], t, &f)) frames++; t += 120; }
    CHECK_EQ(frames, 1);
    /* boşluktan sonra yine kabul */
    t += 3000;
    for (int i = 0; i < 25; i++) { if (sbus_parser_feed(&p, buf[i], t, &f)) frames++; t += 120; }
    CHECK_EQ(frames, 2);
}

int main(void) {
    RUN(test_decode_all_center);
    RUN(test_decode_distinct_values);
    RUN(test_decode_flags);
    RUN(test_decode_rejects_bad_header);
    RUN(test_decode_rejects_bad_footer);
    RUN(test_parser_feeds_full_frame);
    RUN(test_parser_resyncs_after_garbage);
    RUN(test_parser_ignores_gapless_garbage);
    RUN(test_parser_requires_gap_before_each_frame);
    return TEST_RESULT();
}
