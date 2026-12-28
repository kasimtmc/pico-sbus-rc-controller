#ifndef SETTINGS_H
#define SETTINGS_H
#include <stdbool.h>
#include <stdint.h>
#include "config.h"
#include "control.h"
#include "led_types.h"

typedef struct {
    uint8_t steer, throttle, lights, turn, gimbal1, gimbal2;
    uint8_t arm; /* 0–15 ya da CH_NONE */
} chan_map_t;

typedef struct settings {
    chan_map_t ch;
    chan_cfg_t steer, thr, gimbal[2];
    bool gimbal_enabled[2];
    uint8_t thr_fwd_pct, thr_rev_pct;
    uint16_t arm_deadband_us, failsafe_ms;
    uint8_t link_frames;
    uint16_t switch_low_us, switch_high_us;
    uint8_t led_brightness;
    uint16_t blink_ms;
    rgb_t color_white, color_park, color_brake, color_amber;
    uint8_t led_count[CORNER_COUNT];
    led_role_t led_role[CORNER_COUNT][CORNER_MAX_LEDS];
    uint8_t fan_duty;
    uint8_t fan_mode;         /* 0 MOSFET PWM, 1 servo darbesi */
    bool fan_reverse;         /* servo modunda dönüş yönü */
    uint16_t fan_stop_us;     /* servo modunda durma noktası */
    uint16_t fan_span_us;     /* servo modunda %100'ün durma noktasına uzaklığı */
    uint8_t telemetry_hz;
    uint8_t rx_protocol;      /* 0 otomatik, 1 SBUS, 2 iBUS */
    bool batt_enabled;        /* GP26'da voltaj bölücü bağlı */
    uint16_t batt_ratio_x100; /* bölücü oranı ×100 (pil V / ADC V) */
} settings_t;

/* config.h değerleriyle doldurur. */
void settings_defaults(settings_t *s);
/* Tüm alanlar wire format tablosundaki sınırlar içindeyse ve kanal/anahtar kuralları tutuyorsa true. */
bool settings_validate(const settings_t *s);

#endif
