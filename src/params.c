#include "params.h"
#include <stddef.h>

typedef struct {
    uint16_t id;
    const char *name;
    param_type_t type;
    int32_t min, max;
    uint16_t off;   /* settings_t içindeki bayt ofseti */
} entry_t;

#define E(id, name, type, mn, mx, field) {id, name, type, mn, mx, offsetof(settings_t, field)}
#define CHAN(id, name, field) E(id, name, PT_U8, 0, 15, field)
#define CH_CFG(base, p, f) \
    E(base,     p ".trim",    PT_I16,  -500, 500,  f.trim_us), \
    E(base + 1, p ".min",     PT_U16, 1000, 2000, f.min_us), \
    E(base + 2, p ".max",     PT_U16, 1000, 2000, f.max_us), \
    E(base + 3, p ".reverse", PT_BOOL,   0,    1, f.reverse)

static const entry_t table[] = {
    CHAN(1, "ch.steer", ch.steer),
    CHAN(2, "ch.throttle", ch.throttle),
    CHAN(3, "ch.lights", ch.lights),
    CHAN(4, "ch.turn", ch.turn),
    CHAN(5, "ch.gimbal1", ch.gimbal1),
    CHAN(6, "ch.gimbal2", ch.gimbal2),
    E(7, "ch.arm", PT_U8, 0, CH_NONE, ch.arm),
    CH_CFG(10, "steer", steer),
    CH_CFG(20, "thr", thr),
    E(24, "thr.fwd_pct", PT_U8, 0, 100, thr_fwd_pct),
    E(25, "thr.rev_pct", PT_U8, 0, 100, thr_rev_pct),
    E(30, "gimbal1.enabled", PT_BOOL, 0, 1, gimbal_enabled[0]),
    CH_CFG(31, "gimbal1", gimbal[0]),
    E(40, "gimbal2.enabled", PT_BOOL, 0, 1, gimbal_enabled[1]),
    CH_CFG(41, "gimbal2", gimbal[1]),
    E(50, "safety.arm_deadband", PT_U16, 10, 200, arm_deadband_us),
    E(51, "safety.failsafe_ms", PT_U16, 20, 1000, failsafe_ms),
    E(52, "safety.link_frames", PT_U8, 1, 10, link_frames),
    E(60, "switch.low", PT_U16, 1000, 2000, switch_low_us),
    E(61, "switch.high", PT_U16, 1000, 2000, switch_high_us),
    E(70, "led.brightness", PT_U8, 0, 100, led_brightness),
    E(71, "led.blink_ms", PT_U16, 100, 2000, blink_ms),
    E(72, "led.color.white", PT_RGB, 0, 0xFFFFFF, color_white),
    E(73, "led.color.park", PT_RGB, 0, 0xFFFFFF, color_park),
    E(74, "led.color.brake", PT_RGB, 0, 0xFFFFFF, color_brake),
    E(75, "led.color.amber", PT_RGB, 0, 0xFFFFFF, color_amber),
    E(80, "led.count.fl", PT_U8, 0, CORNER_MAX_LEDS, led_count[CORNER_FL]),
    E(81, "led.count.fr", PT_U8, 0, CORNER_MAX_LEDS, led_count[CORNER_FR]),
    E(82, "led.count.rl", PT_U8, 0, CORNER_MAX_LEDS, led_count[CORNER_RL]),
    E(83, "led.count.rr", PT_U8, 0, CORNER_MAX_LEDS, led_count[CORNER_RR]),
    E(90, "fan.duty", PT_U8, 0, 100, fan_duty),
    E(91, "fan.mode", PT_U8, 0, 1, fan_mode),
    E(92, "fan.reverse", PT_BOOL, 0, 1, fan_reverse),
    E(93, "fan.stop_us", PT_U16, 500, 2500, fan_stop_us),
    E(94, "fan.span_us", PT_U16, 0, 1000, fan_span_us),
    E(95, "telemetry.rate_hz", PT_U8, 0, 50, telemetry_hz),
    E(96, "rx.protocol", PT_U8, 0, 2, rx_protocol),
    E(97, "batt.enabled", PT_BOOL, 0, 1, batt_enabled),
    E(98, "batt.ratio", PT_U16, 100, 2000, batt_ratio_x100),
};
#define TABLE_N (sizeof table / sizeof table[0])

#define ROLE_BASE 100
#define ROLE_N (CORNER_COUNT * CORNER_MAX_LEDS)
#define ROLE_NAMES(c) "led.role." c ".0", "led.role." c ".1", "led.role." c ".2", "led.role." c ".3", \
                      "led.role." c ".4", "led.role." c ".5", "led.role." c ".6", "led.role." c ".7"
static const char *const role_names[ROLE_N] = {
    ROLE_NAMES("fl"), ROLE_NAMES("fr"), ROLE_NAMES("rl"), ROLE_NAMES("rr"),
};
_Static_assert(CORNER_COUNT == 4 && CORNER_MAX_LEDS == 8, "role_names kose/LED sayisina bagli");

uint16_t param_count(void) { return (uint16_t)(TABLE_N + ROLE_N); }

/* id'yi çözer: sabit tablo girişi ya da (e == NULL, *role = c*8+i) ile LED rolü. */
static bool lookup(uint16_t id, const entry_t **e, int *role) {
    for (size_t i = 0; i < TABLE_N; i++) {
        if (table[i].id == id) { *e = &table[i]; return true; }
    }
    if (id >= ROLE_BASE && id < ROLE_BASE + ROLE_N) {
        *e = NULL;
        *role = id - ROLE_BASE;
        return true;
    }
    return false;
}

static int32_t read_value(const settings_t *s, const entry_t *e, int role) {
    if (!e) return (int32_t)(&s->led_role[0][0])[role];
    const uint8_t *p = (const uint8_t *)s + e->off;
    switch (e->type) {
    case PT_BOOL: return *(const bool *)p;
    case PT_U8: return *p;
    case PT_I16: return *(const int16_t *)p;
    case PT_U16: return *(const uint16_t *)p;
    case PT_RGB: { const rgb_t *c = (const rgb_t *)p; return (int32_t)((uint32_t)c->r << 16 | c->g << 8 | c->b); }
    }
    return 0;
}

static void write_value(settings_t *s, const entry_t *e, int role, int32_t v) {
    if (!e) { (&s->led_role[0][0])[role] = (led_role_t)v; return; }
    uint8_t *p = (uint8_t *)s + e->off;
    switch (e->type) {
    case PT_BOOL: *(bool *)p = v != 0; break;
    case PT_U8: *p = (uint8_t)v; break;
    case PT_I16: *(int16_t *)p = (int16_t)v; break;
    case PT_U16: *(uint16_t *)p = (uint16_t)v; break;
    case PT_RGB: { rgb_t *c = (rgb_t *)p; c->r = (uint8_t)(v >> 16); c->g = (uint8_t)(v >> 8); c->b = (uint8_t)v; break; }
    }
}

bool param_desc(uint16_t index, param_desc_t *out) {
    settings_t d;
    settings_defaults(&d);
    if (index < TABLE_N) {
        const entry_t *e = &table[index];
        *out = (param_desc_t){e->id, e->type, e->min, e->max, read_value(&d, e, 0), e->name};
        return true;
    }
    if (index < TABLE_N + ROLE_N) {
        int r = index - (int)TABLE_N;
        *out = (param_desc_t){(uint16_t)(ROLE_BASE + r), PT_U8, 0, ROLE_BOTH, read_value(&d, NULL, r), role_names[r]};
        return true;
    }
    return false;
}

bool param_get(const settings_t *s, uint16_t id, int32_t *out) {
    const entry_t *e; int role = 0;
    if (!lookup(id, &e, &role)) return false;
    *out = read_value(s, e, role);
    return true;
}

param_err_t param_set_raw(settings_t *s, uint16_t id, int32_t value) {
    const entry_t *e; int role = 0;
    if (!lookup(id, &e, &role)) return PARAM_BAD_ID;
    int32_t mn = e ? e->min : 0, mx = e ? e->max : ROLE_BOTH;
    if (value < mn || value > mx) return PARAM_OUT_OF_RANGE;
    write_value(s, e, role, value);
    return PARAM_OK;
}

param_err_t param_set(settings_t *s, uint16_t id, int32_t value) {
    settings_t copy = *s;
    param_err_t r = param_set_raw(&copy, id, value);
    if (r != PARAM_OK) return r;
    if (!settings_validate(&copy)) return PARAM_INVALID_COMBO;
    *s = copy;
    return PARAM_OK;
}
