#include <stdint.h>
#include <stdbool.h>
#include "check.h"
#include "config.h"
#include "control.h"

#define RAW_MIN 172
#define RAW_MID 992
#define RAW_MAX 1811

static sbus_frame_t frame(uint16_t steer, uint16_t thr) {
    sbus_frame_t f = {0};
    for (int i = 0; i < SBUS_NUM_CH; i++) f.ch[i] = RAW_MID;
    f.ch[CH_STEER] = steer;
    f.ch[CH_THROTTLE] = thr;
    return f;
}

/* Feeds a neutral frame at t and runs update so the state is armed. */
static void arm(control_state_t *s, uint32_t t) {
    sbus_frame_t f = frame(RAW_MID, RAW_MID);
    for (int i = 0; i < LINK_CONFIRM_FRAMES; i++) control_on_frame(s, &f, t);
    control_update(s, t);
}

/* Bağlantıyı onaylatmak için aynı paketi LINK_CONFIRM_FRAMES kez verir. */
static void feed(control_state_t *s, const sbus_frame_t *f, uint32_t t) {
    for (int i = 0; i < LINK_CONFIRM_FRAMES; i++) control_on_frame(s, f, t);
}

static void test_map_endpoints(void) {
    CHECK_EQ(sbus_to_us(172), 1000);
    CHECK_EQ(sbus_to_us(1811), 2000);
    int mid = sbus_to_us(992);
    CHECK(mid >= 1499 && mid <= 1501);
}

static void test_map_clamps_out_of_range(void) {
    CHECK_EQ(sbus_to_us(0), 1000);
    CHECK_EQ(sbus_to_us(2047), 2000);
}

static void test_apply_channel(void) {
    chan_cfg_t rev = {0, 1000, 2000, true};
    CHECK_EQ(apply_channel(1600, &rev), 1400);
    chan_cfg_t trim = {20, 1000, 2000, false};
    CHECK_EQ(apply_channel(1500, &trim), 1520);
    chan_cfg_t lim = {0, 1100, 2000, false};
    CHECK_EQ(apply_channel(1000, &lim), 1100);
}

static void test_throttle_limit(void) {
    CHECK_EQ(apply_throttle_limit(2000, 50, 100), 1750);
    CHECK_EQ(apply_throttle_limit(1000, 100, 50), 1250);
    CHECK_EQ(apply_throttle_limit(1500, 50, 50), 1500);
}

static void test_link_none_at_boot(void) {
    control_state_t s; control_init(&s);
    control_out_t o = control_update(&s, 0);
    CHECK_EQ(o.link, LINK_NONE);
    CHECK_EQ(o.steer_us, 1500);
    CHECK_EQ(o.throttle_us, 1500);
}

static void test_arms_on_neutral(void) {
    control_state_t s; control_init(&s);
    arm(&s, 0);
    CHECK(s.armed);
    sbus_frame_t f = frame(RAW_MID, RAW_MAX);
    control_on_frame(&s, &f, 10);
    control_out_t o = control_update(&s, 10);
    CHECK_EQ(o.link, LINK_OK);
    CHECK_EQ(o.throttle_us, 2000);
}

static void test_no_arm_when_throttle_held(void) {
    control_state_t s; control_init(&s);
    sbus_frame_t f = frame(RAW_MAX, RAW_MAX);
    feed(&s, &f, 0);
    control_out_t o = control_update(&s, 0);
    CHECK(!s.armed);
    CHECK_EQ(o.throttle_us, 1500);
    CHECK_EQ(o.steer_us, 2000);
}

static void test_failsafe_timeout(void) {
    control_state_t s; control_init(&s);
    arm(&s, 0);
    CHECK_EQ(control_update(&s, 99).link, LINK_OK);
    control_out_t o = control_update(&s, 101);
    CHECK_EQ(o.link, LINK_FAILSAFE);
    CHECK_EQ(o.steer_us, 1500);
    CHECK_EQ(o.throttle_us, 1500);
}

static void test_failsafe_bit_immediate(void) {
    control_state_t s; control_init(&s);
    arm(&s, 0);
    sbus_frame_t f = frame(RAW_MAX, RAW_MAX);
    f.failsafe = true;
    control_on_frame(&s, &f, 10);
    control_out_t o = control_update(&s, 10);
    CHECK_EQ(o.link, LINK_FAILSAFE);
    CHECK_EQ(o.throttle_us, 1500);
    CHECK_EQ(o.steer_us, 1500);
}

static void test_frame_lost_frames_do_not_refresh_link(void) {
    control_state_t s; control_init(&s);
    arm(&s, 0);
    for (uint32_t t = 20; t <= 120; t += 20) {
        sbus_frame_t f = frame(RAW_MID, RAW_MID);
        f.frame_lost = true;
        control_on_frame(&s, &f, t);
    }
    CHECK_EQ(control_update(&s, 120).link, LINK_FAILSAFE);
}

static void test_rearm_requires_neutral_after_failsafe(void) {
    control_state_t s; control_init(&s);
    arm(&s, 0);
    CHECK_EQ(control_update(&s, 200).link, LINK_FAILSAFE);
    sbus_frame_t f = frame(RAW_MID, RAW_MAX);
    feed(&s, &f, 200);
    control_out_t o = control_update(&s, 200);
    CHECK_EQ(o.link, LINK_OK);
    CHECK_EQ(o.throttle_us, 1500);
    arm(&s, 210);
    CHECK(s.armed);
    f = frame(RAW_MID, RAW_MAX);
    control_on_frame(&s, &f, 220);
    CHECK_EQ(control_update(&s, 220).throttle_us, 2000);
}

static void test_switches(void) {
    control_state_t s; control_init(&s);
    sbus_frame_t f = frame(RAW_MID, RAW_MID);
    f.ch[CH_LIGHTS] = RAW_MAX;
    f.ch[CH_TURN] = RAW_MIN;
    feed(&s, &f, 0);
    control_out_t o = control_update(&s, 0);
    CHECK(o.headlights);
    CHECK_EQ(o.turn, -1);
    f.ch[CH_LIGHTS] = RAW_MIN;
    f.ch[CH_TURN] = RAW_MAX;
    control_on_frame(&s, &f, 10);
    o = control_update(&s, 10);
    CHECK(!o.headlights);
    CHECK_EQ(o.turn, 1);
    f.ch[CH_TURN] = RAW_MID;
    control_on_frame(&s, &f, 20);
    CHECK_EQ(control_update(&s, 20).turn, 0);
}

static void test_braking_flag(void) {
    control_state_t s; control_init(&s);
    arm(&s, 0);
    sbus_frame_t f = frame(RAW_MID, RAW_MIN);
    control_on_frame(&s, &f, 10);
    CHECK(control_update(&s, 10).braking);
    f = frame(RAW_MID, RAW_MID);
    control_on_frame(&s, &f, 20);
    CHECK(!control_update(&s, 20).braking);
}

static void test_link_requires_confirm_frames(void) {
    control_state_t s; control_init(&s);
    sbus_frame_t f = frame(RAW_MAX, RAW_MID);
    for (int i = 0; i < LINK_CONFIRM_FRAMES - 1; i++) control_on_frame(&s, &f, (uint32_t)i);
    control_out_t o = control_update(&s, 2);
    CHECK_EQ(o.link, LINK_NONE);
    CHECK_EQ(o.steer_us, 1500);
    CHECK(!s.armed);
    control_on_frame(&s, &f, 3);
    CHECK_EQ(control_update(&s, 3).link, LINK_OK);
}

static void test_failsafe_then_clean_frames_without_update_disarms(void) {
    control_state_t s; control_init(&s);
    arm(&s, 0);
    sbus_frame_t fs = frame(RAW_MID, RAW_MID);
    fs.failsafe = true;
    control_on_frame(&s, &fs, 10);           /* araya control_update girmeden */
    sbus_frame_t f = frame(RAW_MID, RAW_MAX); /* gaz ileride geri dönüyor */
    feed(&s, &f, 11);
    control_out_t o = control_update(&s, 11);
    CHECK_EQ(o.link, LINK_OK);
    CHECK_EQ(o.throttle_us, 1500);
}

static void test_single_frame_lost_keeps_link(void) {
    control_state_t s; control_init(&s);
    arm(&s, 0);
    sbus_frame_t f = frame(RAW_MID, RAW_MID);
    f.frame_lost = true;
    control_on_frame(&s, &f, 20);
    CHECK_EQ(control_update(&s, 20).link, LINK_OK);
    CHECK(s.armed);
}

static void test_reverse_trim_still_clamped_for_out_of_range_raw(void) {
    chan_cfg_t cfg = {30, 1000, 2000, true};
    CHECK_EQ(apply_channel(sbus_to_us(0), &cfg), 2000);    /* 1000 → ters 2000 → +30 → sınır 2000 */
    CHECK_EQ(apply_channel(sbus_to_us(2047), &cfg), 1030); /* 2000 → ters 1000 → +30 */
    chan_cfg_t neg = {-30, 1000, 2000, true};
    CHECK_EQ(apply_channel(sbus_to_us(2047), &neg), 1000); /* 1000 → −30 → sınır 1000 */
}

static void test_throttle_limit_never_exceeds_range(void) {
    CHECK_EQ(apply_throttle_limit(2000, 150, 100), 2000);
    CHECK_EQ(apply_throttle_limit(1000, 100, 150), 1000);
}

static void test_gimbal1_passthrough_even_when_disarmed(void) {
    control_state_t s; control_init(&s);
    sbus_frame_t f = frame(RAW_MID, RAW_MAX); /* gaz ileride: kilit açılmaz */
    f.ch[CH_GIMBAL1] = RAW_MAX;
    feed(&s, &f, 0);
    control_out_t o = control_update(&s, 0);
    CHECK(!s.armed);
    CHECK_EQ(o.gimbal_us[0], 2000);
    f.ch[CH_GIMBAL1] = RAW_MIN;
    feed(&s, &f, 10);
    CHECK_EQ(control_update(&s, 10).gimbal_us[0], 1000);
}

static void test_gimbal_center_without_link(void) {
    control_state_t s; control_init(&s);
    CHECK_EQ(control_update(&s, 0).gimbal_us[0], 1500); /* LINK_NONE */
    arm(&s, 0);
    control_out_t o = control_update(&s, 200);          /* LINK_FAILSAFE */
    CHECK_EQ(o.link, LINK_FAILSAFE);
    CHECK_EQ(o.gimbal_us[0], 1500);
}

static void test_disabled_gimbal2_outputs_no_pulse(void) {
    control_state_t s; control_init(&s);
    CHECK_EQ(control_update(&s, 0).gimbal_us[1], 0);
    sbus_frame_t f = frame(RAW_MID, RAW_MID);
    f.ch[CH_GIMBAL2] = RAW_MAX;
    feed(&s, &f, 0);
    CHECK_EQ(control_update(&s, 0).gimbal_us[1], 0);
    CHECK_EQ(control_update(&s, 200).gimbal_us[1], 0);
}

int main(void) {
    RUN(test_map_endpoints);
    RUN(test_map_clamps_out_of_range);
    RUN(test_apply_channel);
    RUN(test_throttle_limit);
    RUN(test_link_none_at_boot);
    RUN(test_arms_on_neutral);
    RUN(test_no_arm_when_throttle_held);
    RUN(test_failsafe_timeout);
    RUN(test_failsafe_bit_immediate);
    RUN(test_frame_lost_frames_do_not_refresh_link);
    RUN(test_rearm_requires_neutral_after_failsafe);
    RUN(test_switches);
    RUN(test_braking_flag);
    RUN(test_gimbal1_passthrough_even_when_disarmed);
    RUN(test_gimbal_center_without_link);
#if !GIMBAL2_ENABLED
    RUN(test_disabled_gimbal2_outputs_no_pulse);
#endif
    RUN(test_reverse_trim_still_clamped_for_out_of_range_raw);
    RUN(test_throttle_limit_never_exceeds_range);
    RUN(test_single_frame_lost_keeps_link);
    RUN(test_link_requires_confirm_frames);
    RUN(test_failsafe_then_clean_frames_without_update_disarms);
    return TEST_RESULT();
}
