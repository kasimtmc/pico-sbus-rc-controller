#include "hw_pwm.h"
#include "config.h"
#include "hardware/clocks.h"
#include "hardware/gpio.h"
#include "hardware/pwm.h"

#define PWM_WRAP 19999 /* 20 ms = 50 Hz */

void hw_pwm_init(void) {
    gpio_set_function(PIN_SERVO, GPIO_FUNC_PWM);
    gpio_set_function(PIN_ESC, GPIO_FUNC_PWM);
    uint slice = pwm_gpio_to_slice_num(PIN_SERVO); /* GP14 ve GP15 aynı slice (7) */
    pwm_config cfg = pwm_get_default_config();
    pwm_config_set_clkdiv(&cfg, (float)clock_get_hz(clk_sys) / 1000000.0f);
    pwm_config_set_wrap(&cfg, PWM_WRAP);
    pwm_init(slice, &cfg, false);
    hw_pwm_write(US_NEUTRAL, US_NEUTRAL);
    pwm_set_enabled(slice, true);
}

void hw_pwm_write(uint16_t steer_us, uint16_t throttle_us) {
    pwm_set_gpio_level(PIN_SERVO, steer_us);
    pwm_set_gpio_level(PIN_ESC, throttle_us);
}
