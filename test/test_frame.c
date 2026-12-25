#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "check.h"
#include "crc.h"
#include "cobs.h"
#include "frame.h"

#ifndef VECTORS
#error "VECTORS must point to test/vectors/frames.txt"
#endif

typedef struct {
    char name[32];
    uint8_t type, seq;
    uint8_t payload[FRAME_MAX_PAYLOAD];
    size_t plen;
    uint8_t enc[1100];
    size_t elen;
} vec_t;

static vec_t vecs[32];
static int nvecs;

static size_t unhex(const char *s, uint8_t *out) {
    size_t n = 0;
    while (s[0] && s[1] && s[0] != '\n' && s[0] != ' ') {
        unsigned v;
        sscanf(s, "%2x", &v);
        out[n++] = (uint8_t)v;
        s += 2;
    }
    return n;
}

static void load_vectors(void) {
    FILE *f = fopen(VECTORS, "r");
    if (!f) { printf("cannot open %s\n", VECTORS); failures++; return; }
    char line[4096];
    while (fgets(line, sizeof line, f)) {
        if (line[0] == '#' || line[0] == '\n') continue;
        char *fld[5]; int k = 0;
        char *p = line;
        fld[k++] = p;
        while (k < 5 && (p = strstr(p, " | ")) != NULL) { *p = 0; p += 3; fld[k++] = p; }
        if (k != 5) { printf("bad vector line: %s\n", line); failures++; continue; }
        vec_t *v = &vecs[nvecs++];
        snprintf(v->name, sizeof v->name, "%s", fld[0]);
        v->type = (uint8_t)atoi(fld[1]);
        v->seq = (uint8_t)atoi(fld[2]);
        v->plen = unhex(fld[3], v->payload);
        v->elen = unhex(fld[4], v->enc);
    }
    fclose(f);
}

static void test_crc16_check_value(void) {
    CHECK_EQ(crc16_ccitt((const uint8_t *)"123456789", 9), 0x29B1);
    CHECK_EQ(crc16_ccitt((const uint8_t *)"", 0), 0xFFFF);
}

static void test_crc32_check_value(void) {
    CHECK_EQ((unsigned long)crc32_ieee((const uint8_t *)"123456789", 9), 0xCBF43926UL);
}

static void test_vectors_encode(void) {
    CHECK(nvecs >= 9);
    for (int i = 0; i < nvecs; i++) {
        uint8_t out[1100];
        size_t n = frame_encode(vecs[i].type, vecs[i].seq, vecs[i].payload, vecs[i].plen,
                                out, sizeof out);
        if (n != vecs[i].elen || memcmp(out, vecs[i].enc, n) != 0) {
            printf("vector %s: encode mismatch\n", vecs[i].name);
            failures++;
        }
    }
}

static void test_vectors_decode(void) {
    for (int i = 0; i < nvecs; i++) {
        frame_rx_t rx; frame_rx_init(&rx);
        frame_t fr; int got = 0;
        for (size_t j = 0; j < vecs[i].elen; j++) {
            if (frame_rx_feed(&rx, vecs[i].enc[j], &fr)) {
                got++;
                CHECK_EQ(j, vecs[i].elen - 1);
            }
        }
        if (got != 1 || fr.type != vecs[i].type || fr.seq != vecs[i].seq ||
            fr.len != vecs[i].plen || memcmp(fr.payload, vecs[i].payload, fr.len) != 0) {
            printf("vector %s: decode mismatch\n", vecs[i].name);
            failures++;
        }
        CHECK_EQ(frame_rx_errors(&rx), 0);
    }
}

static void test_frame_split_feed(void) {
    uint8_t a[64], b[64];
    uint8_t pa[3] = {1, 0, 3}, pb[2] = {0, 0};
    size_t na = frame_encode(0x11, 5, pa, 3, a, sizeof a);
    size_t nb = frame_encode(0x12, 6, pb, 2, b, sizeof b);
    uint8_t all[128];
    memcpy(all, a, na); memcpy(all + na, b, nb);
    frame_rx_t rx; frame_rx_init(&rx);
    frame_t fr; int got = 0;
    for (size_t i = 0; i < na + nb; i++) {
        if (frame_rx_feed(&rx, all[i], &fr)) {
            if (got == 0) {
                CHECK_EQ(fr.type, 0x11); CHECK_EQ(fr.seq, 5); CHECK_EQ(fr.len, 3);
                CHECK(memcmp(fr.payload, pa, 3) == 0);
            } else {
                CHECK_EQ(fr.type, 0x12); CHECK_EQ(fr.seq, 6); CHECK_EQ(fr.len, 2);
            }
            got++;
        }
    }
    CHECK_EQ(got, 2);
    CHECK_EQ(frame_rx_errors(&rx), 0);
}

static void test_frame_bad_crc_dropped(void) {
    uint8_t p[4] = {9, 8, 7, 6}, out[64];
    size_t n = frame_encode(0x12, 1, p, 4, out, sizeof out);
    out[3] ^= 0x40;  /* corrupt a data byte (not a zero) */
    frame_rx_t rx; frame_rx_init(&rx);
    frame_t fr; int got = 0;
    for (size_t i = 0; i < n; i++) if (frame_rx_feed(&rx, out[i], &fr)) got++;
    CHECK_EQ(got, 0);
    CHECK_EQ(frame_rx_errors(&rx), 1);
}

static void test_frame_too_long_dropped(void) {
    frame_rx_t rx; frame_rx_init(&rx);
    frame_t fr; int got = 0;
    for (int i = 0; i < 600; i++) if (frame_rx_feed(&rx, 0x55, &fr)) got++;
    if (frame_rx_feed(&rx, 0x00, &fr)) got++;
    CHECK_EQ(got, 0);
    uint8_t p[2] = {1, 2}, out[32];
    size_t n = frame_encode(0x18, 9, p, 2, out, sizeof out);
    for (size_t i = 0; i < n; i++) {
        if (frame_rx_feed(&rx, out[i], &fr)) {
            got++;
            CHECK_EQ(fr.type, 0x18); CHECK_EQ(fr.seq, 9); CHECK_EQ(fr.len, 2);
        }
    }
    CHECK_EQ(got, 1);
}

static void test_frame_garbage_then_valid(void) {
    srand(12345);
    frame_rx_t rx; frame_rx_init(&rx);
    frame_t fr; int got = 0;
    for (int i = 0; i < 1000; i++) {
        uint8_t b = (uint8_t)(rand() & 0xFF);
        if (b == 0) b = 1;  /* garbage without terminators; the 0x00 below ends it */
        if (frame_rx_feed(&rx, b, &fr)) got++;
    }
    if (frame_rx_feed(&rx, 0x00, &fr)) got++;
    CHECK_EQ(got, 0);
    uint8_t p[3] = {0xAA, 0, 0xBB}, out[32];
    size_t n = frame_encode(0x12, 42, p, 3, out, sizeof out);
    for (size_t i = 0; i < n; i++) {
        if (frame_rx_feed(&rx, out[i], &fr)) {
            got++;
            CHECK_EQ(fr.type, 0x12); CHECK_EQ(fr.seq, 42); CHECK_EQ(fr.len, 3);
            CHECK(memcmp(fr.payload, p, 3) == 0);
        }
    }
    CHECK_EQ(got, 1);
}

static void test_frame_garbage_with_zeros_never_decodes(void) {
    srand(777);
    frame_rx_t rx; frame_rx_init(&rx);
    frame_t fr; int got = 0;
    for (int i = 0; i < 20000; i++) {
        if (frame_rx_feed(&rx, (uint8_t)(rand() & 0xFF), &fr)) got++;
    }
    CHECK_EQ(got, 0);  /* CRC16 makes an accidental valid frame ~1/65536 per attempt */
}

static void test_encode_too_small_buffer(void) {
    uint8_t p[10] = {1, 2, 3, 4, 5, 6, 7, 8, 9, 10}, out[64];
    size_t need = frame_encode(0x12, 1, p, 10, out, sizeof out);
    CHECK(need > 0);
    CHECK_EQ(frame_encode(0x12, 1, p, 10, out, need - 1), 0);
    CHECK_EQ(frame_encode(0x12, 1, p, 10, out, need), need);
    CHECK_EQ(frame_encode(0x12, 1, p, FRAME_MAX_PAYLOAD + 1, out, sizeof out), 0);
}

static void test_cobs_encode_basic(void) {
    uint8_t in[3] = {0x11, 0x00, 0x22}, out[8];
    size_t n = cobs_encode(in, 3, out);
    CHECK_EQ(n, 4);
    uint8_t exp[4] = {0x02, 0x11, 0x02, 0x22};
    CHECK(memcmp(out, exp, 4) == 0);
}

int main(void) {
    load_vectors();
    RUN(test_crc16_check_value);
    RUN(test_crc32_check_value);
    RUN(test_vectors_encode);
    RUN(test_vectors_decode);
    RUN(test_frame_split_feed);
    RUN(test_frame_bad_crc_dropped);
    RUN(test_frame_too_long_dropped);
    RUN(test_frame_garbage_then_valid);
    RUN(test_frame_garbage_with_zeros_never_decodes);
    RUN(test_encode_too_small_buffer);
    RUN(test_cobs_encode_basic);
    return TEST_RESULT();
}
