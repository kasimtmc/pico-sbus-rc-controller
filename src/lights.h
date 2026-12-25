#ifndef LIGHTS_H
#define LIGHTS_H
#include <stdbool.h>
#include <stdint.h>
#include "control.h"
#include "led_types.h"
#include "settings.h"

/* Bir LED'in rengi (global parlaklık uygulanmamış). */
rgb_t lights_pixel(corner_t c, led_role_t role, const control_out_t *o, uint32_t now_ms, const settings_t *cfg);
rgb_t rgb_scale(rgb_t c, uint8_t pct);
bool status_led(link_t link, uint32_t now_ms);

#endif
