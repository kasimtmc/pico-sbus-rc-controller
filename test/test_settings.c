#include <stdint.h>
#include <stdbool.h>
#include "check.h"
#include "config.h"
#include "settings.h"
#include "fan.h"

static void test_defaults_match_config(void) {
    settings_t s; settings_defaults(&s);
    CHECK_EQ(s.ch.steer, CH_STEER);
    CHECK_EQ(s.ch.gimbal2, CH_GIMBAL2);
    CHECK_EQ(s.ch.arm, CH_ARM);
    CHECK_EQ(s.rx_protocol, RX_PROTOCOL);
    CHECK_EQ(RX_PROTOCOL, 0);
    CHECK(!s.batt_enabled);
    CHECK_EQ(s.batt_ratio_x100, 500);
    CHECK_EQ(CH_ARM, CH_NONE);
    CHECK_EQ(s.steer.max_us, STEER_MAX_US);
    CHECK_EQ(s.led_brightness, LED_BRIGHTNESS_PCT);
    CHECK_EQ(s.led_count[0], 1);
    CHECK_EQ(s.failsafe_ms, FAILSAFE_MS);
    CHECK_EQ(s.link_frames, LINK_CONFIRM_FRAMES);
    CHECK_EQ(s.gimbal_enabled[0], GIMBAL1_ENABLED);
    CHECK_EQ(s.gimbal_enabled[1], GIMBAL2_ENABLED);
    CHECK_EQ(s.led_role[3][0], ROLE_BOTH);
    CHECK_EQ(s.led_role[0][1], 0);
    CHECK_EQ(s.telemetry_hz, 10);
    CHECK_EQ(s.fan_duty, FAN_DUTY_PCT);
    CHECK_EQ(s.fan_mode, FAN_MODE);
    CHECK_EQ(FAN_MODE, 0); /* varsayılan MOSFET PWM: eski kurulumlar değişmez */
    CHECK(!s.fan_reverse);
    /* SG90 soğutucu, Arduino'da (arduino-pico, write 0..180 → 1000..2000 µs) ölçüldü:
     * write(85) en yavaş, write(100) en hızlı. */
    CHECK_EQ(fan_servo_us(1, false, s.fan_stop_us, s.fan_span_us), 1471);   /* ≈ write(85) = 1472 */
    CHECK_EQ(fan_servo_us(100, false, s.fan_stop_us, s.fan_span_us), 1555); /* write(100) */
}

static void test_defaults_valid(void) {
    settings_t s; settings_defaults(&s);
    CHECK(settings_validate(&s));
}

#define REJECT(stmt) do { settings_t c; settings_defaults(&c); stmt; CHECK(!settings_validate(&c)); } while (0)

static void test_validate_rejects(void) {
    REJECT(c.steer.min_us = 2000; c.steer.max_us = 1000);
    REJECT(c.thr.trim_us = 600);
    REJECT(c.thr_fwd_pct = 101);
    REJECT(c.switch_low_us = 1800);
    REJECT(c.ch.throttle = 16);
    REJECT(c.ch.arm = 17);
    REJECT(c.rx_protocol = 3);
    REJECT(c.fan_mode = 2);
    REJECT(c.fan_stop_us = 499);
    REJECT(c.fan_stop_us = 2501);
    REJECT(c.fan_span_us = 1001);
    REJECT(c.batt_ratio_x100 = 99);
    REJECT(c.batt_ratio_x100 = 2001);
    REJECT(c.led_count[2] = 9);
    REJECT(c.failsafe_ms = 10);
    REJECT(c.link_frames = 0);
    REJECT(c.led_role[0][0] = 3);
}

/* Gaz aralığı nötrü (1500) kesin içermeli: thr.min < 1500 < thr.max. */
static void test_validate_throttle_range_must_contain_neutral(void) {
    REJECT(c.thr.min_us = 1500);
    REJECT(c.thr.min_us = 1600);
    REJECT(c.thr.max_us = 1500);
    REJECT(c.thr.max_us = 1400);
    settings_t c; settings_defaults(&c);
    c.thr.min_us = 1499; c.thr.max_us = 1501;
    CHECK(settings_validate(&c));
}

int main(void) {
    RUN(test_defaults_match_config);
    RUN(test_defaults_valid);
    RUN(test_validate_rejects);
    RUN(test_validate_throttle_range_must_contain_neutral);
    return TEST_RESULT();
}
