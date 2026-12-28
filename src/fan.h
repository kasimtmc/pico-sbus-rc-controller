#ifndef FAN_H
#define FAN_H
#include <stdbool.h>
#include <stdint.h>

/* PWM karşılaştırma seviyesi: %0 → 0 (kapalı), %100 → wrap+1 (sürekli açık). %100 üstü %100 sayılır. */
uint16_t fan_pwm_level(uint8_t duty_pct, uint16_t wrap);
/* Servo modunda darbe genişliği (µs): stop_us ± %×span_us/100 (reverse ise eksi yönde),
 * 500–2500'e kırpılır. %0 → 0 (darbe yok, servo durur). Varsayılan 1472/928, Arduino Servo write(90..180) ile aynı. */
uint16_t fan_servo_us(uint8_t duty_pct, bool reverse, uint16_t stop_us, uint16_t span_us);

#endif
