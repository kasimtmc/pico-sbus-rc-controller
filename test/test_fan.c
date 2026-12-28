#include "check.h"
#include "fan.h"

static void test_fan_level_scales_duty(void) {
    CHECK_EQ(fan_pwm_level(0, 999), 0);
    CHECK_EQ(fan_pwm_level(50, 999), 500);
    CHECK_EQ(fan_pwm_level(100, 999), 1000); /* wrap+1 = sürekli açık */
}

static void test_fan_level_clamps_over_100(void) {
    CHECK_EQ(fan_pwm_level(150, 999), 1000);
}

static void test_servo_us_maps_duty(void) {
    CHECK_EQ(fan_servo_us(0, false, 1500, 500), 0);      /* %0: darbe yok, servo durur */
    CHECK_EQ(fan_servo_us(1, false, 1500, 500), 1505);
    CHECK_EQ(fan_servo_us(50, false, 1500, 500), 1750);
    CHECK_EQ(fan_servo_us(100, false, 1500, 500), 2000); /* write(180): tam hız, ileri */
}

static void test_servo_us_reverse(void) {
    CHECK_EQ(fan_servo_us(0, true, 1500, 500), 0);
    CHECK_EQ(fan_servo_us(40, true, 1500, 500), 1300);
    CHECK_EQ(fan_servo_us(100, true, 1500, 500), 1000);  /* write(0) */
}

static void test_servo_us_clamps_over_100(void) {
    CHECK_EQ(fan_servo_us(150, false, 1500, 500), 2000);
    CHECK_EQ(fan_servo_us(150, true, 1500, 500), 1000);
}

static void test_servo_us_stop_and_span(void) {
    /* Durma noktası kaymış servo: writeMicroseconds gibi istenen yere */
    CHECK_EQ(fan_servo_us(0, false, 2300, 100), 0);
    CHECK_EQ(fan_servo_us(50, false, 2300, 100), 2350);
    CHECK_EQ(fan_servo_us(100, true, 700, 100), 600);
    /* 500–2500 dışına çıkmaz */
    CHECK_EQ(fan_servo_us(100, false, 2450, 200), 2500);
    CHECK_EQ(fan_servo_us(100, true, 550, 200), 500);
}

int main(void) {
    RUN(test_fan_level_scales_duty);
    RUN(test_fan_level_clamps_over_100);
    RUN(test_servo_us_maps_duty);
    RUN(test_servo_us_reverse);
    RUN(test_servo_us_clamps_over_100);
    RUN(test_servo_us_stop_and_span);
    return TEST_RESULT();
}
