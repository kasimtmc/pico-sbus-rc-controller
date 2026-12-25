#ifndef HW_PWM_H
#define HW_PWM_H
#include <stdint.h>
void hw_pwm_init(void); /* 50 Hz, 1 tick = 1 µs; servo/ESC 1500, gimbal: açık eksen 1500, kapalı eksen darbesiz */
void hw_pwm_write(uint16_t steer_us, uint16_t throttle_us);
void hw_pwm_write_gimbal(uint16_t g1_us, uint16_t g2_us); /* 0 = darbe yok */
void hw_fan_init(void); /* GP10, FAN_PWM_HZ, açılışta FAN_DUTY_PCT */
void hw_fan_set(uint8_t duty_pct); /* hw_fan_init'ten sonra, istendiği kadar çağrılabilir */

#endif
