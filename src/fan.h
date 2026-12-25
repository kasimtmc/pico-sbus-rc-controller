#ifndef FAN_H
#define FAN_H
#include <stdint.h>

/* PWM karşılaştırma seviyesi: %0 → 0 (kapalı), %100 → wrap+1 (sürekli açık). %100 üstü %100 sayılır. */
uint16_t fan_pwm_level(uint8_t duty_pct, uint16_t wrap);

#endif
