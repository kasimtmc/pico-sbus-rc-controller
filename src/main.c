#include "pico/stdlib.h"
#include "hardware/watchdog.h"
#include "pico/stdio_usb.h"
#include <stdio.h>
#include "config.h"
#include "control.h"
#include "debug.h"
#include "hw_pwm.h"
#include "hw_sbus.h"
#include "hw_ws2812.h"
#include "lights.h"
#include "sbus.h"

static const uint8_t corner_counts[CORNER_COUNT] = CORNER_LED_COUNT;
static const led_role_t corner_roles[CORNER_COUNT][CORNER_MAX_LEDS] = CORNER_ROLES;

static uint32_t now_ms(void) { return to_ms_since_boot(get_absolute_time()); }

static void update_lights(const control_out_t *o, uint32_t now) {
    rgb_t px[CORNER_MAX_LEDS];
    for (int c = 0; c < CORNER_COUNT; c++) {
        uint8_t n = corner_counts[c];
        for (uint8_t i = 0; i < n; i++) {
            px[i] = rgb_scale(lights_pixel((corner_t)c, corner_roles[c][i], o, now), LED_BRIGHTNESS_PCT);
        }
        hw_ws2812_show((corner_t)c, px, n);
    }
}

int main(void) {
    hw_pwm_init(); /* önce: servo/ESC hemen nötr görür */
    hw_fan_init();
    stdio_init_all();
    hw_sbus_init();
    hw_ws2812_init();
#ifdef PICO_DEFAULT_LED_PIN
    gpio_init(PICO_DEFAULT_LED_PIN);
    gpio_set_dir(PICO_DEFAULT_LED_PIN, GPIO_OUT);
#endif

    sbus_parser_t parser;
    sbus_parser_init(&parser);
    control_state_t ctl;
    control_init(&ctl);
    uint32_t next_lights_ms = 0;
    uint32_t next_debug_ms = 0;

    /* Döngü takılırsa (hard fault, kilitlenme) kart sıfırlanır: PWM durur, ESC kendi failsafe'ine geçer. */
    watchdog_enable(WATCHDOG_MS, true);

    for (;;) {
        watchdog_update();
        uint8_t byte;
        sbus_frame_t frame;
        while (hw_sbus_read(&byte)) {
            if (sbus_parser_feed(&parser, byte, time_us_32(), &frame)) {
                control_on_frame(&ctl, &frame, now_ms());
            }
        }

        uint32_t now = now_ms();
        control_out_t out = control_update(&ctl, now);
        hw_pwm_write(out.steer_us, out.throttle_us);
        hw_pwm_write_gimbal(out.gimbal_us[0], out.gimbal_us[1]);

#ifdef PICO_DEFAULT_LED_PIN
        gpio_put(PICO_DEFAULT_LED_PIN, status_led(out.link, now));
#endif
        if ((int32_t)(now - next_lights_ms) >= 0) {
            next_lights_ms = now + LIGHTS_UPDATE_MS;
            update_lights(&out, now);
        }
#if DEBUG_PRINT_ENABLED
        /* USB yazımı en fazla PICO_STDIO_USB_STDOUT_TIMEOUT_US (CMake'te 2 ms) bekler: watchdog'a takılmaz. */
        if ((int32_t)(now - next_debug_ms) >= 0 && stdio_usb_connected()) {
            next_debug_ms = now + DEBUG_PRINT_MS;
            char line[DEBUG_LINE_MAX];
            debug_format(line, sizeof line, &ctl.last, &out, ctl.armed);
            fputs(line, stdout);
        }
#endif
    }
}
