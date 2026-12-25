#include "fan.h"

uint16_t fan_pwm_level(uint8_t duty_pct, uint16_t wrap) {
    if (duty_pct > 100) {
        duty_pct = 100;
    }
    return (uint16_t)(((uint32_t)wrap + 1u) * duty_pct / 100u);
}
