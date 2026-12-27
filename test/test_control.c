#include <stdint.h>
#include <stdbool.h>
#include "check.h"
#include "config.h"
#include "control.h"
#include "settings.h"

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
static void arm(control_state_t *s, uint32_t t, const settings_t *cfg) {
    sbus_frame_t f = frame(RAW_MID, RAW_MID);
    for (int i = 0; i < LINK_CONFIRM_FRAMES; i++) control_on_frame(s, &f, t, cfg);
    control_update(s, t, cfg, false);
}

/* Bağlantıyı onaylatmak için aynı paketi LINK_CONFIRM_FRAMES kez verir. */
static void feed(control_state_t *s, const sbus_frame_t *f, uint32_t t, const settings_t *cfg) {
    for (int i = 0; i < LINK_CONFIRM_FRAMES; i++) control_on_frame(s, f, t, cfg);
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
    settings_t cfg; settings_defaults(&cfg);
    control_state_t s; control_init(&s);
    control_out_t o = control_update(&s, 0, &cfg, false);
    CHECK_EQ(o.link, LINK_NONE);
    CHECK_EQ(o.steer_us, 1500);
    CHECK_EQ(o.throttle_us, 1500);
}

static void test_arms_on_neutral(void) {
    settings_t cfg; settings_defaults(&cfg);
    control_state_t s; control_init(&s);
    arm(&s, 0, &cfg);
    CHECK(s.armed);
    sbus_frame_t f = frame(RAW_MID, RAW_MAX);
    control_on_frame(&s, &f, 10, &cfg);
    control_out_t o = control_update(&s, 10, &cfg, false);
    CHECK_EQ(o.link, LINK_OK);
    CHECK_EQ(o.throttle_us, 2000);
}

static void test_no_arm_when_throttle_held(void) {
    settings_t cfg; settings_defaults(&cfg);
    control_state_t s; control_init(&s);
    sbus_frame_t f = frame(RAW_MAX, RAW_MAX);
    feed(&s, &f, 0, &cfg);
    control_out_t o = control_update(&s, 0, &cfg, false);
    CHECK(!s.armed);
    CHECK_EQ(o.throttle_us, 1500);
    CHECK_EQ(o.steer_us, 2000);
}

static void test_failsafe_timeout(void) {
    settings_t cfg; settings_defaults(&cfg);
    control_state_t s; control_init(&s);
    arm(&s, 0, &cfg);
    CHECK_EQ(control_update(&s, 99, &cfg, false).link, LINK_OK);
    control_out_t o = control_update(&s, 101, &cfg, false);
    CHECK_EQ(o.link, LINK_FAILSAFE);
    CHECK_EQ(o.steer_us, 1500);
    CHECK_EQ(o.throttle_us, 1500);
}

static void test_failsafe_bit_immediate(void) {
    settings_t cfg; settings_defaults(&cfg);
    control_state_t s; control_init(&s);
    arm(&s, 0, &cfg);
    sbus_frame_t f = frame(RAW_MAX, RAW_MAX);
    f.failsafe = true;
    control_on_frame(&s, &f, 10, &cfg);
    control_out_t o = control_update(&s, 10, &cfg, false);
    CHECK_EQ(o.link, LINK_FAILSAFE);
    CHECK_EQ(o.throttle_us, 1500);
    CHECK_EQ(o.steer_us, 1500);
}

static void test_frame_lost_frames_do_not_refresh_link(void) {
    settings_t cfg; settings_defaults(&cfg);
    control_state_t s; control_init(&s);
    arm(&s, 0, &cfg);
    for (uint32_t t = 20; t <= 120; t += 20) {
        sbus_frame_t f = frame(RAW_MID, RAW_MID);
        f.frame_lost = true;
        control_on_frame(&s, &f, t, &cfg);
    }
    CHECK_EQ(control_update(&s, 120, &cfg, false).link, LINK_FAILSAFE);
}

static void test_rearm_requires_neutral_after_failsafe(void) {
    settings_t cfg; settings_defaults(&cfg);
    control_state_t s; control_init(&s);
    arm(&s, 0, &cfg);
    CHECK_EQ(control_update(&s, 200, &cfg, false).link, LINK_FAILSAFE);
    sbus_frame_t f = frame(RAW_MID, RAW_MAX);
    feed(&s, &f, 200, &cfg);
    control_out_t o = control_update(&s, 200, &cfg, false);
    CHECK_EQ(o.link, LINK_OK);
    CHECK_EQ(o.throttle_us, 1500);
    arm(&s, 210, &cfg);
    CHECK(s.armed);
    f = frame(RAW_MID, RAW_MAX);
    control_on_frame(&s, &f, 220, &cfg);
    CHECK_EQ(control_update(&s, 220, &cfg, false).throttle_us, 2000);
}

static void test_switches(void) {
    settings_t cfg; settings_defaults(&cfg);
    control_state_t s; control_init(&s);
    sbus_frame_t f = frame(RAW_MID, RAW_MID);
    f.ch[CH_LIGHTS] = RAW_MAX;
    f.ch[CH_TURN] = RAW_MIN;
    feed(&s, &f, 0, &cfg);
    control_out_t o = control_update(&s, 0, &cfg, false);
    CHECK(o.headlights);
    CHECK_EQ(o.turn, -1);
    f.ch[CH_LIGHTS] = RAW_MIN;
    f.ch[CH_TURN] = RAW_MAX;
    control_on_frame(&s, &f, 10, &cfg);
    o = control_update(&s, 10, &cfg, false);
    CHECK(!o.headlights);
    CHECK_EQ(o.turn, 1);
    f.ch[CH_TURN] = RAW_MID;
    control_on_frame(&s, &f, 20, &cfg);
    CHECK_EQ(control_update(&s, 20, &cfg, false).turn, 0);
}

static void test_braking_flag(void) {
    settings_t cfg; settings_defaults(&cfg);
    control_state_t s; control_init(&s);
    arm(&s, 0, &cfg);
    sbus_frame_t f = frame(RAW_MID, RAW_MIN);
    control_on_frame(&s, &f, 10, &cfg);
    CHECK(control_update(&s, 10, &cfg, false).braking);
    f = frame(RAW_MID, RAW_MID);
    control_on_frame(&s, &f, 20, &cfg);
    CHECK(!control_update(&s, 20, &cfg, false).braking);
}

static void test_link_requires_confirm_frames(void) {
    settings_t cfg; settings_defaults(&cfg);
    control_state_t s; control_init(&s);
    sbus_frame_t f = frame(RAW_MAX, RAW_MID);
    for (int i = 0; i < LINK_CONFIRM_FRAMES - 1; i++) control_on_frame(&s, &f, (uint32_t)i, &cfg);
    control_out_t o = control_update(&s, 2, &cfg, false);
    CHECK_EQ(o.link, LINK_NONE);
    CHECK_EQ(o.steer_us, 1500);
    CHECK(!s.armed);
    control_on_frame(&s, &f, 3, &cfg);
    CHECK_EQ(control_update(&s, 3, &cfg, false).link, LINK_OK);
}

static void test_failsafe_then_clean_frames_without_update_disarms(void) {
    settings_t cfg; settings_defaults(&cfg);
    control_state_t s; control_init(&s);
    arm(&s, 0, &cfg);
    sbus_frame_t fs = frame(RAW_MID, RAW_MID);
    fs.failsafe = true;
    control_on_frame(&s, &fs, 10, &cfg);           /* araya control_update girmeden */
    sbus_frame_t f = frame(RAW_MID, RAW_MAX); /* gaz ileride geri dönüyor */
    feed(&s, &f, 11, &cfg);
    control_out_t o = control_update(&s, 11, &cfg, false);
    CHECK_EQ(o.link, LINK_OK);
    CHECK_EQ(o.throttle_us, 1500);
}

static void test_single_frame_lost_keeps_link(void) {
    settings_t cfg; settings_defaults(&cfg);
    control_state_t s; control_init(&s);
    arm(&s, 0, &cfg);
    sbus_frame_t f = frame(RAW_MID, RAW_MID);
    f.frame_lost = true;
    control_on_frame(&s, &f, 20, &cfg);
    CHECK_EQ(control_update(&s, 20, &cfg, false).link, LINK_OK);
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
    settings_t cfg; settings_defaults(&cfg);
    control_state_t s; control_init(&s);
    sbus_frame_t f = frame(RAW_MID, RAW_MAX); /* gaz ileride: kilit açılmaz */
    f.ch[CH_GIMBAL1] = RAW_MAX;
    feed(&s, &f, 0, &cfg);
    control_out_t o = control_update(&s, 0, &cfg, false);
    CHECK(!s.armed);
    CHECK_EQ(o.gimbal_us[0], 2000);
    f.ch[CH_GIMBAL1] = RAW_MIN;
    feed(&s, &f, 10, &cfg);
    CHECK_EQ(control_update(&s, 10, &cfg, false).gimbal_us[0], 1000);
}

static void test_gimbal_center_without_link(void) {
    settings_t cfg; settings_defaults(&cfg);
    control_state_t s; control_init(&s);
    CHECK_EQ(control_update(&s, 0, &cfg, false).gimbal_us[0], 1500); /* LINK_NONE */
    arm(&s, 0, &cfg);
    control_out_t o = control_update(&s, 200, &cfg, false);          /* LINK_FAILSAFE */
    CHECK_EQ(o.link, LINK_FAILSAFE);
    CHECK_EQ(o.gimbal_us[0], 1500);
}

static void test_disabled_gimbal2_outputs_no_pulse(void) {
    settings_t cfg; settings_defaults(&cfg);
    control_state_t s; control_init(&s);
    CHECK_EQ(control_update(&s, 0, &cfg, false).gimbal_us[1], 0);
    sbus_frame_t f = frame(RAW_MID, RAW_MID);
    f.ch[CH_GIMBAL2] = RAW_MAX;
    feed(&s, &f, 0, &cfg);
    CHECK_EQ(control_update(&s, 0, &cfg, false).gimbal_us[1], 0);
    CHECK_EQ(control_update(&s, 200, &cfg, false).gimbal_us[1], 0);
}

static void test_runtime_channel_map(void) {
    settings_t cfg; settings_defaults(&cfg);
    cfg.ch.steer = 1;
    control_state_t s; control_init(&s);
    sbus_frame_t f = frame(RAW_MID, RAW_MID);
    f.ch[0] = RAW_MIN;
    f.ch[1] = RAW_MAX;
    feed(&s, &f, 0, &cfg);
    CHECK_EQ(control_update(&s, 0, &cfg, false).steer_us, 2000);
}

static void test_runtime_failsafe_ms(void) {
    settings_t cfg; settings_defaults(&cfg);
    cfg.failsafe_ms = 300;
    control_state_t s; control_init(&s);
    arm(&s, 0, &cfg);
    CHECK_EQ(control_update(&s, 200, &cfg, false).link, LINK_OK);
    CHECK_EQ(control_update(&s, 301, &cfg, false).link, LINK_FAILSAFE);
}

static void test_config_mode_holds_esc_neutral(void) {
    settings_t cfg; settings_defaults(&cfg);
    control_state_t s; control_init(&s);
    arm(&s, 0, &cfg);
    CHECK(s.armed);
    sbus_frame_t f = frame(RAW_MID, RAW_MAX);
    feed(&s, &f, 0, &cfg);
    control_out_t o = control_update(&s, 0, &cfg, true);
    CHECK_EQ(o.throttle_us, 1500);
    CHECK(!s.armed);
    CHECK(!o.braking);
}

static void test_config_mode_steering_live(void) {
    settings_t cfg; settings_defaults(&cfg);
    control_state_t s; control_init(&s);
    sbus_frame_t f = frame(RAW_MAX, RAW_MID);
    feed(&s, &f, 0, &cfg);
    CHECK_EQ(control_update(&s, 0, &cfg, true).steer_us, 2000);
    cfg.steer.trim_us = 20;
    f = frame(RAW_MID, RAW_MID);
    feed(&s, &f, 0, &cfg);
    CHECK_EQ(control_update(&s, 0, &cfg, true).steer_us, 1520);
}

static void test_config_mode_blocks_arming(void) {
    settings_t cfg; settings_defaults(&cfg);
    control_state_t s; control_init(&s);
    sbus_frame_t f = frame(RAW_MID, RAW_MID);
    feed(&s, &f, 0, &cfg);
    control_update(&s, 0, &cfg, true);
    CHECK(!s.armed);
}

static void test_config_exit_requires_neutral_to_rearm(void) {
    settings_t cfg; settings_defaults(&cfg);
    control_state_t s; control_init(&s);
    sbus_frame_t f = frame(RAW_MID, RAW_MAX);
    feed(&s, &f, 0, &cfg);
    control_update(&s, 0, &cfg, true);
    CHECK_EQ(control_update(&s, 0, &cfg, false).throttle_us, 1500);
    CHECK(!s.armed);
    f = frame(RAW_MID, RAW_MID);
    feed(&s, &f, 10, &cfg);
    control_update(&s, 10, &cfg, false);
    CHECK(s.armed);
    f = frame(RAW_MID, RAW_MAX);
    feed(&s, &f, 20, &cfg);
    CHECK(control_update(&s, 20, &cfg, false).throttle_us > 1500);
}

static void test_config_mode_failsafe_still_works(void) {
    settings_t cfg; settings_defaults(&cfg);
    control_state_t s; control_init(&s);
    sbus_frame_t f = frame(RAW_MID, RAW_MID);
    feed(&s, &f, 0, &cfg);
    CHECK_EQ(control_update(&s, 0, &cfg, true).link, LINK_OK);
    CHECK_EQ(control_update(&s, 200, &cfg, true).link, LINK_FAILSAFE);
}

/* Arm kararı ESC'ye gidecek gaz çıkışına bakar: trim/min ile kaymış gazda orta çubuk arm etmez. */
static void test_trimmed_throttle_centred_stick_does_not_arm(void) {
    settings_t cfg; settings_defaults(&cfg);
    cfg.thr.trim_us = 200;
    control_state_t s; control_init(&s);
    sbus_frame_t f = frame(RAW_MID, RAW_MID);
    feed(&s, &f, 0, &cfg);
    control_out_t o = control_update(&s, 0, &cfg, false);
    CHECK(!s.armed);
    CHECK_EQ(o.throttle_us, 1500);
    /* çubuk, çıkışı 1500'e getiren noktaya (1300 us) gelince arm olur */
    f = frame(RAW_MID, 664);
    feed(&s, &f, 10, &cfg);
    o = control_update(&s, 10, &cfg, false);
    CHECK(s.armed);
    CHECK_EQ(o.throttle_us, 1500);
}

static void test_offset_min_centred_stick_does_not_arm(void) {
    settings_t cfg; settings_defaults(&cfg);
    cfg.thr.min_us = 1600; /* doğrulamayı atlayarak: control yine de güvenli olmalı */
    control_state_t s; control_init(&s);
    sbus_frame_t f = frame(RAW_MID, RAW_MID);
    feed(&s, &f, 0, &cfg);
    control_out_t o = control_update(&s, 0, &cfg, false);
    CHECK(!s.armed);
    CHECK_EQ(o.throttle_us, 1500);
    f = frame(RAW_MID, RAW_MIN);
    feed(&s, &f, 10, &cfg);
    o = control_update(&s, 10, &cfg, false);
    CHECK(!s.armed);
    CHECK_EQ(o.throttle_us, 1500);
}

static void test_reversed_and_limited_throttle_still_arms(void) {
    settings_t cfg; settings_defaults(&cfg);
    cfg.thr.reverse = true;
    cfg.thr_fwd_pct = 50;
    control_state_t s; control_init(&s);
    arm(&s, 0, &cfg);
    CHECK(s.armed);
    sbus_frame_t f = frame(RAW_MID, RAW_MIN);
    feed(&s, &f, 10, &cfg);
    CHECK_EQ(control_update(&s, 10, &cfg, false).throttle_us, 1750);
}

/* Flash yazımından sonra bağlantı yeniden onaylanmalı: link_frames geçerli paket gelene kadar FAILSAFE. */
/* Arm anahtarı: ch.arm atanınca kilit yalnız anahtar üst konumdayken ve gaz nötrdeyken açılır. */
#define ARM_CH 9
static sbus_frame_t frame_sw(uint16_t thr, uint16_t sw) {
    sbus_frame_t f = frame(RAW_MID, thr);
    f.ch[ARM_CH] = sw;
    return f;
}

static void test_arm_switch_default_none_keeps_auto_arm(void) {
    settings_t cfg; settings_defaults(&cfg);
    CHECK_EQ(cfg.ch.arm, CH_NONE);
    control_state_t s; control_init(&s);
    sbus_frame_t f = frame_sw(RAW_MID, RAW_MIN); /* başka kanaldaki alt konum etkisiz */
    feed(&s, &f, 0, &cfg);
    control_update(&s, 0, &cfg, false);
    CHECK(s.armed);
}

static void test_arm_switch_off_blocks_arming(void) {
    settings_t cfg; settings_defaults(&cfg);
    cfg.ch.arm = ARM_CH;
    control_state_t s; control_init(&s);
    sbus_frame_t f = frame_sw(RAW_MID, RAW_MIN);
    feed(&s, &f, 0, &cfg);
    control_out_t o = control_update(&s, 0, &cfg, false);
    CHECK(!s.armed);
    CHECK_EQ(o.throttle_us, 1500);
    f = frame_sw(RAW_MID, RAW_MID); /* orta konum da kapalı sayılır */
    control_on_frame(&s, &f, 10, &cfg);
    control_update(&s, 10, &cfg, false);
    CHECK(!s.armed);
}

static void test_arm_switch_on_arms_at_neutral(void) {
    settings_t cfg; settings_defaults(&cfg);
    cfg.ch.arm = ARM_CH;
    control_state_t s; control_init(&s);
    sbus_frame_t f = frame_sw(RAW_MID, RAW_MAX);
    feed(&s, &f, 0, &cfg);
    control_update(&s, 0, &cfg, false);
    CHECK(s.armed);
    f = frame_sw(RAW_MAX, RAW_MAX);
    control_on_frame(&s, &f, 10, &cfg);
    CHECK_EQ(control_update(&s, 10, &cfg, false).throttle_us, 2000);
}

static void test_arm_switch_on_with_throttle_held_does_not_arm(void) {
    settings_t cfg; settings_defaults(&cfg);
    cfg.ch.arm = ARM_CH;
    control_state_t s; control_init(&s);
    sbus_frame_t f = frame_sw(RAW_MAX, RAW_MIN);
    feed(&s, &f, 0, &cfg);
    control_update(&s, 0, &cfg, false);
    f = frame_sw(RAW_MAX, RAW_MAX); /* gaz açıkken anahtar çevrilir: araç fırlamamalı */
    control_on_frame(&s, &f, 10, &cfg);
    control_out_t o = control_update(&s, 10, &cfg, false);
    CHECK(!s.armed);
    CHECK_EQ(o.throttle_us, 1500);
    f = frame_sw(RAW_MID, RAW_MAX); /* gaz nötre gelince açılır */
    control_on_frame(&s, &f, 20, &cfg);
    control_update(&s, 20, &cfg, false);
    CHECK(s.armed);
}

static void test_arm_switch_off_disarms_immediately(void) {
    settings_t cfg; settings_defaults(&cfg);
    cfg.ch.arm = ARM_CH;
    control_state_t s; control_init(&s);
    sbus_frame_t f = frame_sw(RAW_MID, RAW_MAX);
    feed(&s, &f, 0, &cfg);
    control_update(&s, 0, &cfg, false);
    CHECK(s.armed);
    f = frame_sw(RAW_MAX, RAW_MID); /* gaz açıkken anahtar indirilir */
    control_on_frame(&s, &f, 10, &cfg);
    control_out_t o = control_update(&s, 10, &cfg, false);
    CHECK(!s.armed);
    CHECK_EQ(o.throttle_us, 1500);
    f = frame_sw(RAW_MAX, RAW_MAX); /* yeniden açılınca da önce nötr gerekir */
    control_on_frame(&s, &f, 20, &cfg);
    CHECK_EQ(control_update(&s, 20, &cfg, false).throttle_us, 1500);
}

static void test_relink_requires_fresh_confirm_frames(void) {
    settings_t cfg; settings_defaults(&cfg);
    control_state_t s; control_init(&s);
    arm(&s, 0, &cfg);
    CHECK_EQ(control_update(&s, 0, &cfg, false).link, LINK_OK);
    control_relink(&s);
    CHECK(!s.armed);
    control_out_t o = control_update(&s, 1, &cfg, false);
    CHECK_EQ(o.link, LINK_FAILSAFE);
    CHECK_EQ(o.throttle_us, 1500);
    sbus_frame_t f = frame(RAW_MID, RAW_MID);
    for (int i = 0; i < LINK_CONFIRM_FRAMES - 1; i++) control_on_frame(&s, &f, 2, &cfg);
    CHECK_EQ(control_update(&s, 2, &cfg, false).link, LINK_FAILSAFE);
    control_on_frame(&s, &f, 3, &cfg);
    CHECK_EQ(control_update(&s, 3, &cfg, false).link, LINK_OK);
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
    RUN(test_runtime_channel_map);
    RUN(test_runtime_failsafe_ms);
    RUN(test_config_mode_holds_esc_neutral);
    RUN(test_config_mode_steering_live);
    RUN(test_config_mode_blocks_arming);
    RUN(test_config_exit_requires_neutral_to_rearm);
    RUN(test_config_mode_failsafe_still_works);
    RUN(test_trimmed_throttle_centred_stick_does_not_arm);
    RUN(test_offset_min_centred_stick_does_not_arm);
    RUN(test_reversed_and_limited_throttle_still_arms);
    RUN(test_relink_requires_fresh_confirm_frames);
    RUN(test_arm_switch_default_none_keeps_auto_arm);
    RUN(test_arm_switch_off_blocks_arming);
    RUN(test_arm_switch_on_arms_at_neutral);
    RUN(test_arm_switch_on_with_throttle_held_does_not_arm);
    RUN(test_arm_switch_off_disarms_immediately);
    return TEST_RESULT();
}
