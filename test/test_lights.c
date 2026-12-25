#include <stdint.h>
#include <stdbool.h>
#include "check.h"
#include "config.h"
#include "lights.h"

static const rgb_t WHITE = COLOR_WHITE, PARK = COLOR_PARK, BRAKE = COLOR_BRAKE, AMBER = COLOR_AMBER, OFF = {0, 0, 0};

#define CHECK_RGB(got, want) do { rgb_t _x = (got), _y = (want); \
    CHECK_EQ(_x.r, _y.r); CHECK_EQ(_x.g, _y.g); CHECK_EQ(_x.b, _y.b); } while (0)

static control_out_t ok(void) {
    control_out_t o = { .steer_us = 1500, .throttle_us = 1500, .link = LINK_OK };
    return o;
}

static void test_headlights_front_white(void) {
    control_out_t o = ok();
    o.headlights = true;
    CHECK_RGB(lights_pixel(CORNER_FL, ROLE_LAMP, &o, 0), WHITE);
    o.headlights = false;
    CHECK_RGB(lights_pixel(CORNER_FL, ROLE_LAMP, &o, 0), OFF);
}

static void test_rear_park_and_brake(void) {
    control_out_t o = ok();
    o.headlights = true;
    CHECK_RGB(lights_pixel(CORNER_RL, ROLE_LAMP, &o, 0), PARK);
    o.headlights = false;
    o.braking = true;
    CHECK_RGB(lights_pixel(CORNER_RL, ROLE_LAMP, &o, 0), BRAKE);
}

static void test_left_signal_blinks(void) {
    control_out_t o = ok();
    o.turn = -1;
    CHECK_RGB(lights_pixel(CORNER_FL, ROLE_SIGNAL, &o, 0), AMBER);
    CHECK_RGB(lights_pixel(CORNER_FL, ROLE_SIGNAL, &o, 400), OFF);
    CHECK_RGB(lights_pixel(CORNER_FR, ROLE_SIGNAL, &o, 0), OFF);
}

static void test_both_role_signal_overrides_brake(void) {
    control_out_t o = ok();
    o.braking = true;
    o.turn = -1;
    CHECK_RGB(lights_pixel(CORNER_RL, ROLE_BOTH, &o, 0), AMBER);
    CHECK_RGB(lights_pixel(CORNER_RL, ROLE_BOTH, &o, 400), BRAKE);
}

static void test_hazard_on_failsafe(void) {
    control_out_t o = ok();
    o.link = LINK_FAILSAFE;
    for (int c = 0; c < CORNER_COUNT; c++) {
        CHECK_RGB(lights_pixel((corner_t)c, ROLE_SIGNAL, &o, 0), AMBER);
    }
}

static void test_rgb_scale(void) {
    rgb_t in = {255, 100, 0};
    rgb_t want = {102, 40, 0};
    CHECK_RGB(rgb_scale(in, 40), want);
}

static void test_status_led(void) {
    CHECK(status_led(LINK_OK, 0));
    CHECK(status_led(LINK_OK, 777));
    CHECK(status_led(LINK_NONE, 0));
    CHECK(!status_led(LINK_NONE, 600));
    CHECK(status_led(LINK_FAILSAFE, 50));
    CHECK(!status_led(LINK_FAILSAFE, 150));
}

int main(void) {
    RUN(test_headlights_front_white);
    RUN(test_rear_park_and_brake);
    RUN(test_left_signal_blinks);
    RUN(test_both_role_signal_overrides_brake);
    RUN(test_hazard_on_failsafe);
    RUN(test_rgb_scale);
    RUN(test_status_led);
    return TEST_RESULT();
}
