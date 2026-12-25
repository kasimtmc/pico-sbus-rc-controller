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
    gpio_set_function(PIN_FAN, GPIO_FUNC_PWM);
    uint slice = pwm_gpio_to_slice_num(PIN_FAN); /* GP10: slice 5, servolardan bağımsız */
    fan_wrap = (uint16_t)(clock_get_hz(clk_sys) / FAN_PWM_HZ - 1); /* bölücü 1 */
    pwm_config cfg = pwm_get_default_config();
    pwm_config_set_wrap(&cfg, fan_wrap);
    pwm_init(slice, &cfg, false);
    hw_fan_set(FAN_DUTY_PCT);
    pwm_set_enabled(slice, true);
}

void hw_fan_set(uint8_t duty_pct) {
    pwm_set_gpio_level(PIN_FAN, fan_pwm_level(duty_pct, fan_wrap));
}
