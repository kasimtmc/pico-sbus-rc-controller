#include "lights.h"
#include "config.h"

static const rgb_t C_OFF = {0, 0, 0};

static bool is_front(corner_t c) { return c == CORNER_FL || c == CORNER_FR; }
static bool is_left(corner_t c) { return c == CORNER_FL || c == CORNER_RL; }

static rgb_t lamp_color(corner_t c, const control_out_t *o, const settings_t *cfg) {
    if (is_front(c)) {
        return o->headlights ? cfg->color_white : C_OFF;
    }
    if (o->braking) return cfg->color_brake;
    return o->headlights ? cfg->color_park : C_OFF;
}

static bool signal_on(corner_t c, const control_out_t *o, uint32_t now_ms, const settings_t *cfg) {
    bool active = o->link == LINK_FAILSAFE
               || (o->turn == -1 && is_left(c))
               || (o->turn == 1 && !is_left(c));
    return active && (now_ms % cfg->blink_ms) < cfg->blink_ms / 2;
}

rgb_t lights_pixel(corner_t c, led_role_t role, const control_out_t *o, uint32_t now_ms, const settings_t *cfg) {
    switch (role) {
    case ROLE_LAMP:
        return lamp_color(c, o, cfg);
    case ROLE_SIGNAL:
        return signal_on(c, o, now_ms, cfg) ? cfg->color_amber : C_OFF;
    case ROLE_BOTH:
    default:
        return signal_on(c, o, now_ms, cfg) ? cfg->color_amber : lamp_color(c, o, cfg);
    }
}

rgb_t rgb_scale(rgb_t c, uint8_t pct) {
    rgb_t r = {
        (uint8_t)(c.r * pct / 100),
        (uint8_t)(c.g * pct / 100),
        (uint8_t)(c.b * pct / 100),
    };
    return r;
}

bool status_led(link_t link, uint32_t now_ms) {
    switch (link) {
    case LINK_OK:
        return true;
    case LINK_FAILSAFE:
        return (now_ms % 200) < 100; /* 5 Hz */
    case LINK_NONE:
    default:
        return (now_ms % 1000) < 500; /* 1 Hz */
    }
}
