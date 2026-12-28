#include "fan.h"

uint16_t fan_pwm_level(uint8_t duty_pct, uint16_t wrap) {
    if (duty_pct > 100) {
        duty_pct = 100;
    }
    return (uint16_t)(((uint32_t)wrap + 1u) * duty_pct / 100u);
}

uint16_t fan_servo_us(uint8_t duty_pct, bool reverse, uint16_t stop_us, uint16_t span_us) {
    if (duty_pct == 0) {
        return 0; /* darbe yok: servo durur (bazı servolar hızı yalnız dar bir bantta ayarlar) */
    }
    if (duty_pct > 100) {
        duty_pct = 100;
    }
    int32_t d = (int32_t)span_us * duty_pct / 100;
    int32_t us = reverse ? (int32_t)stop_us - d : (int32_t)stop_us + d;
    if (us < 500) us = 500;
    if (us > 2500) us = 2500;
    return (uint16_t)us;
}
