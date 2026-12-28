#include "settings.h"

#define CHAN_CFG_VALID(P) (P##_MIN_US >= US_MIN && P##_MAX_US <= US_MAX && P##_MIN_US < P##_MAX_US)
_Static_assert(CHAN_CFG_VALID(STEER), "STEER_MIN_US/MAX_US 1000-2000 araliginda ve MIN < MAX olmali");
_Static_assert(CHAN_CFG_VALID(THROTTLE), "THROTTLE_MIN_US/MAX_US 1000-2000 araliginda ve MIN < MAX olmali");
_Static_assert(CHAN_CFG_VALID(GIMBAL1), "GIMBAL1_MIN_US/MAX_US 1000-2000 araliginda ve MIN < MAX olmali");
_Static_assert(CHAN_CFG_VALID(GIMBAL2), "GIMBAL2_MIN_US/MAX_US 1000-2000 araliginda ve MIN < MAX olmali");
_Static_assert(THROTTLE_MIN_US < US_NEUTRAL && US_NEUTRAL < THROTTLE_MAX_US,
               "THROTTLE_MIN_US < 1500 < THROTTLE_MAX_US olmali (gaz nötrü aralikta)");
_Static_assert(THROTTLE_FWD_PCT <= 100 && THROTTLE_REV_PCT <= 100, "Gaz limiti en fazla %100 olabilir");

void settings_defaults(settings_t *s) {
    static const uint8_t counts[CORNER_COUNT] = CORNER_LED_COUNT;
    static const led_role_t roles[CORNER_COUNT][CORNER_MAX_LEDS] = CORNER_ROLES;
    *s = (settings_t){
        .ch = {CH_STEER, CH_THROTTLE, CH_LIGHTS, CH_TURN, CH_GIMBAL1, CH_GIMBAL2, CH_ARM},
        .steer = {STEER_TRIM_US, STEER_MIN_US, STEER_MAX_US, STEER_REVERSE},
        .thr = {THROTTLE_TRIM_US, THROTTLE_MIN_US, THROTTLE_MAX_US, THROTTLE_REVERSE},
        .gimbal = {
            {GIMBAL1_TRIM_US, GIMBAL1_MIN_US, GIMBAL1_MAX_US, GIMBAL1_REVERSE},
            {GIMBAL2_TRIM_US, GIMBAL2_MIN_US, GIMBAL2_MAX_US, GIMBAL2_REVERSE},
        },
        .gimbal_enabled = {GIMBAL1_ENABLED, GIMBAL2_ENABLED},
        .thr_fwd_pct = THROTTLE_FWD_PCT,
        .thr_rev_pct = THROTTLE_REV_PCT,
        .arm_deadband_us = ARM_DEADBAND_US,
        .failsafe_ms = FAILSAFE_MS,
        .link_frames = LINK_CONFIRM_FRAMES,
        .switch_low_us = SWITCH_LOW_US,
        .switch_high_us = SWITCH_HIGH_US,
        .led_brightness = LED_BRIGHTNESS_PCT,
        .blink_ms = BLINK_PERIOD_MS,
        .color_white = COLOR_WHITE,
        .color_park = COLOR_PARK,
        .color_brake = COLOR_BRAKE,
        .color_amber = COLOR_AMBER,
        .fan_duty = FAN_DUTY_PCT,
        .fan_mode = FAN_MODE,
        .fan_reverse = FAN_REVERSE,
        .fan_stop_us = FAN_SERVO_STOP_US,
        .fan_span_us = FAN_SERVO_SPAN_US,
        .telemetry_hz = 10,
        .rx_protocol = RX_PROTOCOL,
        .batt_enabled = false,
        .batt_ratio_x100 = BATT_RATIO_X100,
    };
    for (int c = 0; c < CORNER_COUNT; c++) {
        s->led_count[c] = counts[c];
        for (int i = 0; i < CORNER_MAX_LEDS; i++) {
            s->led_role[c][i] = roles[c][i];
        }
    }
}

static bool in_range(int32_t v, int32_t lo, int32_t hi) {
    return v >= lo && v <= hi;
}

static bool chan_ok(const chan_cfg_t *c) {
    return in_range(c->trim_us, -500, 500)
        && in_range(c->min_us, 1000, 2000)
        && in_range(c->max_us, 1000, 2000)
        && c->min_us < c->max_us;
}

bool settings_validate(const settings_t *s) {
    const uint8_t *ch = &s->ch.steer;
    for (int i = 0; i < 6; i++) {
        if (ch[i] > 15) return false;
    }
    if (s->ch.arm > CH_NONE) return false;
    if (!chan_ok(&s->steer) || !chan_ok(&s->thr) || !chan_ok(&s->gimbal[0]) || !chan_ok(&s->gimbal[1])) {
        return false;
    }
    /* Gaz aralığı nötrü içermeli: yoksa ESC hiç 1500 göremez ve araç arm olamaz (ya da kaymış gazla gider). */
    if (!(s->thr.min_us < US_NEUTRAL && US_NEUTRAL < s->thr.max_us)) return false;
    if (s->thr_fwd_pct > 100 || s->thr_rev_pct > 100) return false;
    if (!in_range(s->arm_deadband_us, 10, 200)) return false;
    if (!in_range(s->failsafe_ms, 20, 1000)) return false;
    if (!in_range(s->link_frames, 1, 10)) return false;
    if (!in_range(s->switch_low_us, 1000, 2000) || !in_range(s->switch_high_us, 1000, 2000)
        || s->switch_low_us >= s->switch_high_us) {
        return false;
    }
    if (s->led_brightness > 100) return false;
    if (!in_range(s->blink_ms, 100, 2000)) return false;
    if (s->fan_duty > 100 || s->telemetry_hz > 50) return false;
    if (s->rx_protocol > 2) return false;
    if (s->fan_mode > 1) return false;
    if (!in_range(s->fan_stop_us, 500, 2500) || s->fan_span_us > 1000) return false;
    if (s->batt_ratio_x100 < 100 || s->batt_ratio_x100 > 2000) return false;
    for (int c = 0; c < CORNER_COUNT; c++) {
        if (s->led_count[c] > CORNER_MAX_LEDS) return false;
        for (int i = 0; i < CORNER_MAX_LEDS; i++) {
            if ((unsigned)s->led_role[c][i] > ROLE_BOTH) return false;
        }
    }
    return true;
}
