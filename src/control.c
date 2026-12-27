#include "control.h"
#include "config.h"
#include "settings.h"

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

void control_relink(control_state_t *s) {
    s->streak = 0;
    s->armed = false;
}

void control_on_frame(control_state_t *s, const sbus_frame_t *f, uint32_t now_ms, const settings_t *cfg) {
    if (f->failsafe) {
        s->last.failsafe = true; /* kanal verisi güvenilmez: sadece bayrağı tut */
        s->streak = 0;
        s->armed = false;        /* araya control_update girmese de kilit kapanır */
        return;
    }
    if (f->frame_lost) {
        return; /* geçerli sayılmaz, bağlantıyı yenilemez; seriyi de bozmaz (100 ms kuralı karar verir) */
    }
    if (s->streak > 0 && (uint32_t)(now_ms - s->last_valid_ms) > cfg->failsafe_ms) {
        s->streak = 0; /* uzun aradan sonra gelen paket yeni bir seri başlatır */
    }
    if (s->streak < cfg->link_frames) {
        s->streak++;
    }
    s->last = *f;
    s->last_valid_ms = now_ms;
    if (s->streak >= cfg->link_frames) {
        s->have_frame = true;
    }
}

static int8_t turn_from_us(uint16_t us, const settings_t *cfg) {
    if (us < cfg->switch_low_us) return -1;
    if (us > cfg->switch_high_us) return 1;
    return 0;
}

control_out_t control_update(control_state_t *s, uint32_t now_ms, const settings_t *cfg, bool config_mode) {
    const uint8_t gimbal_ch[2] = {cfg->ch.gimbal1, cfg->ch.gimbal2};
    control_out_t o = {
        .steer_us = US_NEUTRAL, .throttle_us = US_NEUTRAL, .link = LINK_NONE,
        .braking = false, .headlights = false, .turn = 0,
    };
    for (int i = 0; i < 2; i++) {
        o.gimbal_us[i] = cfg->gimbal_enabled[i] ? US_NEUTRAL : 0; /* bağlantı yoksa orta; kapalıysa darbe yok */
    }
    if (!s->have_frame) {
        s->armed = false;
        return o;
    }
    if (s->last.failsafe || s->streak < cfg->link_frames
        || (uint32_t)(now_ms - s->last_valid_ms) > cfg->failsafe_ms) {
        s->armed = false;
        o.link = LINK_FAILSAFE;
        return o;
    }
    o.link = LINK_OK;

    o.steer_us = apply_channel(sbus_to_us(s->last.ch[cfg->ch.steer]), &cfg->steer);

    uint16_t thr_in = sbus_to_us(s->last.ch[cfg->ch.throttle]);
    /* Arm kararı ESC'ye gidecek değere bakar (trim/min/max/reverse/limit sonrası), ham çubuğa değil:
     * kaymış bir gaz ayarında çubuk ortadayken araç kendiliğinden gitmesin. */
    uint16_t thr_out = apply_throttle_limit(apply_channel(thr_in, &cfg->thr), cfg->thr_fwd_pct, cfg->thr_rev_pct);
    int32_t thr_dev = (int32_t)thr_out - US_NEUTRAL;
    /* Arm anahtarı atandıysa yalnız üst konumu izin verir; inince kilit hemen kapanır. */
    bool arm_allowed = cfg->ch.arm == CH_NONE
        || sbus_to_us(s->last.ch[cfg->ch.arm]) > cfg->switch_high_us;
    if (config_mode) {
        s->armed = false; /* ayar modu: arm yok, ESC nötr; çıkışta gaz nötre gelmeden arm olmaz */
    } else if (!arm_allowed) {
        s->armed = false; /* anahtar kapalı: yeniden açılınca da gaz nötrü beklenir */
    } else if (!s->armed && thr_dev >= -cfg->arm_deadband_us && thr_dev <= cfg->arm_deadband_us) {
        s->armed = true; /* gaz çıkışı nötr görüldü: kilit açılır */
    }
    if (s->armed) {
        o.throttle_us = thr_out;
    }
    o.braking = o.throttle_us < US_NEUTRAL - cfg->arm_deadband_us;

    for (int i = 0; i < 2; i++) {
        if (cfg->gimbal_enabled[i]) {
            o.gimbal_us[i] = apply_channel(sbus_to_us(s->last.ch[gimbal_ch[i]]), &cfg->gimbal[i]);
        }
    }

    o.headlights = sbus_to_us(s->last.ch[cfg->ch.lights]) > US_NEUTRAL;
    o.turn = turn_from_us(sbus_to_us(s->last.ch[cfg->ch.turn]), cfg);
    return o;
}
