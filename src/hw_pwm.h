#ifndef HW_PWM_H
#define HW_PWM_H
#include <stdbool.h>
#include <stdint.h>
void hw_pwm_init(void); /* 50 Hz, 1 tick = 1 µs; servo/ESC 1500, gimbal: açık eksen 1500, kapalı eksen darbesiz */
void hw_pwm_write(uint16_t steer_us, uint16_t throttle_us);
void hw_pwm_write_gimbal(uint16_t g1_us, uint16_t g2_us); /* 0 = darbe yok */
/* GP10: FAN_PWM_HZ (MOSFET), GP0: 50 Hz servo darbesi. İkisi de düşük başlar. */
void hw_fan_init(void);
/* mode 0: GP10 doluluk, GP0 düşük. mode 1: GP0 servo darbesi (fan_servo_us), GP10 düşük. */
void hw_fan_set(uint8_t mode, uint8_t duty_pct, bool reverse, uint16_t stop_us, uint16_t span_us);

#endif
