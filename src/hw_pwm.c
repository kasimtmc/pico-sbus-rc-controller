#include "hw_pwm.h"
#include "config.h"
#include "fan.h"
#include "hardware/clocks.h"
#include "hardware/gpio.h"
#include "hardware/pwm.h"

#define PWM_WRAP 19999 /* 20 ms = 50 Hz */

static uint16_t fan_wrap;

static void slice_init(uint pin_a, uint pin_b) {
    gpio_set_function(pin_a, GPIO_FUNC_PWM);
    gpio_set_function(pin_b, GPIO_FUNC_PWM);
    pwm_config cfg = pwm_get_default_config();
    pwm_config_set_clkdiv(&cfg, (float)clock_get_hz(clk_sys) / 1000000.0f);
    pwm_config_set_wrap(&cfg, PWM_WRAP);
    pwm_init(pwm_gpio_to_slice_num(pin_a), &cfg, false);
}

void hw_pwm_init(void) {
    slice_init(PIN_SERVO, PIN_ESC);       /* GP14/GP15: slice 7 */
    slice_init(PIN_GIMBAL1, PIN_GIMBAL2); /* GP12/GP13: slice 6 */
    hw_pwm_write(US_NEUTRAL, US_NEUTRAL);
    hw_pwm_write_gimbal(GIMBAL1_ENABLED ? US_NEUTRAL : 0, GIMBAL2_ENABLED ? US_NEUTRAL : 0);
    pwm_set_enabled(pwm_gpio_to_slice_num(PIN_SERVO), true);
    pwm_set_enabled(pwm_gpio_to_slice_num(PIN_GIMBAL1), true);
}

void hw_pwm_write(uint16_t steer_us, uint16_t throttle_us) {
    pwm_set_gpio_level(PIN_SERVO, steer_us);
    pwm_set_gpio_level(PIN_ESC, throttle_us);
}

void hw_pwm_write_gimbal(uint16_t g1_us, uint16_t g2_us) {
    pwm_set_gpio_level(PIN_GIMBAL1, g1_us);
    pwm_set_gpio_level(PIN_GIMBAL2, g2_us);
}

void hw_fan_init(void) {
    /* GP10: MOSFET fanı, bölücü 1 ile FAN_PWM_HZ. GP0: servo kartlı fan, 1 tick = 1 µs, 20 ms. */
    fan_wrap = (uint16_t)(clock_get_hz(clk_sys) / FAN_PWM_HZ - 1);
    pwm_config cfg = pwm_get_default_config();
    pwm_config_set_wrap(&cfg, fan_wrap);
    pwm_init(pwm_gpio_to_slice_num(PIN_FAN), &cfg, false); /* slice 5 */
    pwm_set_gpio_level(PIN_FAN, 0);
    gpio_set_function(PIN_FAN, GPIO_FUNC_PWM);

    pwm_config srv = pwm_get_default_config();
    pwm_config_set_clkdiv(&srv, (float)clock_get_hz(clk_sys) / 1000000.0f);
    pwm_config_set_wrap(&srv, PWM_WRAP);
    pwm_init(pwm_gpio_to_slice_num(PIN_FAN_SERVO), &srv, false); /* slice 0; GP1 (B) PIO'da, etkilenmez */
    pwm_set_gpio_level(PIN_FAN_SERVO, 0);
    gpio_set_function(PIN_FAN_SERVO, GPIO_FUNC_PWM);

    pwm_set_enabled(pwm_gpio_to_slice_num(PIN_FAN), true);
    pwm_set_enabled(pwm_gpio_to_slice_num(PIN_FAN_SERVO), true);
}

void hw_fan_set(uint8_t mode, uint8_t duty_pct, bool reverse, uint16_t stop_us, uint16_t span_us) {
    pwm_set_gpio_level(PIN_FAN, mode == 0 ? fan_pwm_level(duty_pct, fan_wrap) : 0);
    pwm_set_gpio_level(PIN_FAN_SERVO, mode == 1 ? fan_servo_us(duty_pct, reverse, stop_us, span_us) : 0);
}
