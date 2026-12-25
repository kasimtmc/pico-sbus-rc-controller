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

int main(void) {
    RUN(test_fan_level_scales_duty);
    RUN(test_fan_level_clamps_over_100);
    return TEST_RESULT();
}
