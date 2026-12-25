#ifndef LIGHTS_H
#define LIGHTS_H
#include <stdbool.h>
#include <stdint.h>
#include "control.h"

typedef struct { uint8_t r, g, b; } rgb_t;
typedef enum { CORNER_FL, CORNER_FR, CORNER_RL, CORNER_RR, CORNER_COUNT } corner_t;
typedef enum { ROLE_LAMP, ROLE_SIGNAL, ROLE_BOTH } led_role_t;

/* Bir LED'in rengi (global parlaklık uygulanmamış). */
rgb_t lights_pixel(corner_t c, led_role_t role, const control_out_t *o, uint32_t now_ms);
rgb_t rgb_scale(rgb_t c, uint8_t pct);
bool status_led(link_t link, uint32_t now_ms);

#endif
