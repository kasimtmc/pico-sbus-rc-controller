#include "lights.h"
#include "config.h"

static const rgb_t C_OFF = {0, 0, 0};
static const rgb_t C_WHITE = COLOR_WHITE;
static const rgb_t C_PARK = COLOR_PARK;
static const rgb_t C_BRAKE = COLOR_BRAKE;
static const rgb_t C_AMBER = COLOR_AMBER;

static bool is_front(corner_t c) { return c == CORNER_FL || c == CORNER_FR; }
static bool is_left(corner_t c) { return c == CORNER_FL || c == CORNER_RL; }

static rgb_t lamp_color(corner_t c, const control_out_t *o) {
    if (is_front(c)) {
        return o->headlights ? C_WHITE : C_OFF;
    }
    if (o->braking) return C_BRAKE;
    return o->headlights ? C_PARK : C_OFF;
}

static bool signal_on(corner_t c, const control_out_t *o, uint32_t now_ms) {
    bool active = o->link == LINK_FAILSAFE
               || (o->turn == -1 && is_left(c))
               || (o->turn == 1 && !is_left(c));
    return active && (now_ms % BLINK_PERIOD_MS) < BLINK_PERIOD_MS / 2;
}

rgb_t lights_pixel(corner_t c, led_role_t role, const control_out_t *o, uint32_t now_ms) {
    switch (role) {
    case ROLE_LAMP:
        return lamp_color(c, o);
    case ROLE_SIGNAL:
        return signal_on(c, o, now_ms) ? C_AMBER : C_OFF;
    case ROLE_BOTH:
    default:
        return signal_on(c, o, now_ms) ? C_AMBER : lamp_color(c, o);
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
