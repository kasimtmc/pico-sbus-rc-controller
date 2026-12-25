#include <string.h>
#include "check.h"
#include "debug.h"

static void test_debug_line_contents(void) {
    sbus_frame_t f = {0};
    for (int i = 0; i < SBUS_NUM_CH; i++) f.ch[i] = (uint16_t)(172 + i);
    control_out_t o = { .steer_us = 1600, .throttle_us = 1400, .link = LINK_OK,
                        .braking = true, .headlights = true, .turn = -1, .gimbal_us = {1550, 0} };
    char buf[DEBUG_LINE_MAX];
    int n = debug_format(buf, sizeof buf, &f, &o, true);
    CHECK(n > 0 && (size_t)n < sizeof buf);
    CHECK(strstr(buf, "link=OK") != NULL);
    CHECK(strstr(buf, "arm=1") != NULL);
    CHECK(strstr(buf, "ch=172,173,174,175,176,177,178,179,180,181,182,183,184,185,186,187") != NULL);
    CHECK(strstr(buf, "steer=1600") != NULL);
    CHECK(strstr(buf, "thr=1400") != NULL);
    CHECK(strstr(buf, "g1=1550") != NULL);
    CHECK(strstr(buf, "g2=0") != NULL);
    CHECK(strstr(buf, "lights=1") != NULL);
    CHECK(strstr(buf, "turn=L") != NULL);
    CHECK(strstr(buf, "brake=1") != NULL);
    CHECK_EQ(buf[n - 1], '\n');
}

static void test_debug_link_names(void) {
    sbus_frame_t f = {0};
    control_out_t o = {0};
    char buf[DEBUG_LINE_MAX];
    o.link = LINK_NONE;     debug_format(buf, sizeof buf, &f, &o, false); CHECK(strstr(buf, "link=NONE") != NULL);
    o.link = LINK_FAILSAFE; debug_format(buf, sizeof buf, &f, &o, false); CHECK(strstr(buf, "link=FAILSAFE") != NULL);
    o.turn = 1;             debug_format(buf, sizeof buf, &f, &o, false); CHECK(strstr(buf, "turn=R") != NULL);
    o.turn = 0;             debug_format(buf, sizeof buf, &f, &o, false); CHECK(strstr(buf, "turn=-") != NULL);
}

static void test_debug_never_overflows_small_buffer(void) {
    sbus_frame_t f = {0};
    for (int i = 0; i < SBUS_NUM_CH; i++) f.ch[i] = 2047;
    control_out_t o = {0};
    char buf[16];
    memset(buf, 'X', sizeof buf);
    debug_format(buf, sizeof buf, &f, &o, false);
    CHECK_EQ(buf[sizeof buf - 1], '\0');
}

int main(void) {
    RUN(test_debug_line_contents);
    RUN(test_debug_link_names);
    RUN(test_debug_never_overflows_small_buffer);
    return TEST_RESULT();
}
