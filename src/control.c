#include "control.h"
#include "config.h"

#define CHAN_CFG_VALID(P) (P##_MIN_US >= US_MIN && P##_MAX_US <= US_MAX && P##_MIN_US < P##_MAX_US)
_Static_assert(CHAN_CFG_VALID(STEER), "STEER_MIN_US/MAX_US 1000-2000 araliginda ve MIN < MAX olmali");
_Static_assert(CHAN_CFG_VALID(THROTTLE), "THROTTLE_MIN_US/MAX_US 1000-2000 araliginda ve MIN < MAX olmali");
_Static_assert(CHAN_CFG_VALID(GIMBAL1), "GIMBAL1_MIN_US/MAX_US 1000-2000 araliginda ve MIN < MAX olmali");
_Static_assert(CHAN_CFG_VALID(GIMBAL2), "GIMBAL2_MIN_US/MAX_US 1000-2000 araliginda ve MIN < MAX olmali");
_Static_assert(THROTTLE_FWD_PCT <= 100 && THROTTLE_REV_PCT <= 100, "Gaz limiti en fazla %100 olabilir");

static const chan_cfg_t steer_cfg = {STEER_TRIM_US, STEER_MIN_US, STEER_MAX_US, STEER_REVERSE};
static const chan_cfg_t throttle_cfg = {THROTTLE_TRIM_US, THROTTLE_MIN_US, THROTTLE_MAX_US, THROTTLE_REVERSE};
static const chan_cfg_t gimbal_cfg[2] = {
    {GIMBAL1_TRIM_US, GIMBAL1_MIN_US, GIMBAL1_MAX_US, GIMBAL1_REVERSE},
    {GIMBAL2_TRIM_US, GIMBAL2_MIN_US, GIMBAL2_MAX_US, GIMBAL2_REVERSE},
};
static const bool gimbal_enabled[2] = {GIMBAL1_ENABLED, GIMBAL2_ENABLED};
static const uint8_t gimbal_ch[2] = {CH_GIMBAL1, CH_GIMBAL2};

static int32_t clamp(int32_t v, int32_t lo, int32_t hi) {
    return v < lo ? lo : (v > hi ? hi : v);
}

uint16_t sbus_to_us(uint16_t raw) {
    int32_t us = US_MIN + ((int32_t)raw - SBUS_RAW_MIN) * (US_MAX - US_MIN) / (SBUS_RAW_MAX - SBUS_RAW_MIN);
    return (uint16_t)clamp(us, US_MIN, US_MAX);
}

uint16_t apply_channel(uint16_t us, const chan_cfg_t *cfg) {
    int32_t v = us;
    if (cfg->reverse) {
        v = 2 * US_NEUTRAL - v;
    }
    v += cfg->trim_us;
    return (uint16_t)clamp(v, cfg->min_us, cfg->max_us);
}

uint16_t apply_throttle_limit(uint16_t us, uint8_t fwd_pct, uint8_t rev_pct) {
    int32_t d = (int32_t)us - US_NEUTRAL;
    d = d * (d >= 0 ? fwd_pct : rev_pct) / 100;
    return (uint16_t)clamp(US_NEUTRAL + d, US_MIN, US_MAX);
}

void control_init(control_state_t *s) {
    *s = (control_state_t){0};
}

void control_on_frame(control_state_t *s, const sbus_frame_t *f, uint32_t now_ms) {
    if (f->failsafe) {
        s->last.failsafe = true; /* kanal verisi güvenilmez: sadece bayrağı tut */
        s->streak = 0;
        s->armed = false;        /* araya control_update girmese de kilit kapanır */
        return;
    }
    if (f->frame_lost) {
        return; /* geçerli sayılmaz, bağlantıyı yenilemez; seriyi de bozmaz (100 ms kuralı karar verir) */
    }
    if (s->streak > 0 && (uint32_t)(now_ms - s->last_valid_ms) > FAILSAFE_MS) {
        s->streak = 0; /* uzun aradan sonra gelen paket yeni bir seri başlatır */
    }
    if (s->streak < LINK_CONFIRM_FRAMES) {
        s->streak++;
    }
    s->last = *f;
    s->last_valid_ms = now_ms;
    if (s->streak >= LINK_CONFIRM_FRAMES) {
        s->have_frame = true;
    }
}

static int8_t turn_from_us(uint16_t us) {
    if (us < SWITCH_LOW_US) return -1;
    if (us > SWITCH_HIGH_US) return 1;
    return 0;
}

control_out_t control_update(control_state_t *s, uint32_t now_ms) {
    control_out_t o = {
        .steer_us = US_NEUTRAL, .throttle_us = US_NEUTRAL, .link = LINK_NONE,
        .braking = false, .headlights = false, .turn = 0,
    };
    for (int i = 0; i < 2; i++) {
        o.gimbal_us[i] = gimbal_enabled[i] ? US_NEUTRAL : 0; /* bağlantı yoksa orta; kapalıysa darbe yok */
    }
    if (!s->have_frame) {
        s->armed = false;
        return o;
    }
    if (s->last.failsafe || s->streak < LINK_CONFIRM_FRAMES
        || (uint32_t)(now_ms - s->last_valid_ms) > FAILSAFE_MS) {
        s->armed = false;
        o.link = LINK_FAILSAFE;
        return o;
    }
    o.link = LINK_OK;

    o.steer_us = apply_channel(sbus_to_us(s->last.ch[CH_STEER]), &steer_cfg);

    uint16_t thr_in = sbus_to_us(s->last.ch[CH_THROTTLE]);
    int32_t thr_dev = (int32_t)thr_in - US_NEUTRAL;
    if (!s->armed && thr_dev >= -ARM_DEADBAND_US && thr_dev <= ARM_DEADBAND_US) {
        s->armed = true; /* gaz nötr görüldü: kilit açılır */
    }
    if (s->armed) {
        o.throttle_us = apply_throttle_limit(apply_channel(thr_in, &throttle_cfg), THROTTLE_FWD_PCT, THROTTLE_REV_PCT);
    }
    o.braking = o.throttle_us < US_NEUTRAL - ARM_DEADBAND_US;

    for (int i = 0; i < 2; i++) {
        if (gimbal_enabled[i]) {
            o.gimbal_us[i] = apply_channel(sbus_to_us(s->last.ch[gimbal_ch[i]]), &gimbal_cfg[i]);
        }
    }

    o.headlights = sbus_to_us(s->last.ch[CH_LIGHTS]) > US_NEUTRAL;
    o.turn = turn_from_us(sbus_to_us(s->last.ch[CH_TURN]));
    return o;
}
