#ifndef HW_PWM_H
#define HW_PWM_H
#include <stdint.h>
void hw_pwm_init(void); /* 50 Hz, 1 tick = 1 µs, başlangıç 1500/1500 */
void hw_pwm_write(uint16_t steer_us, uint16_t throttle_us);
#endif
