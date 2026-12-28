#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include "check.h"
#include "params.h"

static void test_count_is_83(void) {
    CHECK_EQ(param_count(), 83);
    param_desc_t d;
    CHECK(param_desc(74, &d));
    CHECK(!param_desc(83, &d));
}

static void test_ids_unique_and_names_unique(void) {
    for (uint16_t i = 0; i < param_count(); i++) {
        param_desc_t a; CHECK(param_desc(i, &a));
        CHECK(a.name != NULL && a.name[0] != 0);
        for (uint16_t j = i + 1; j < param_count(); j++) {
            param_desc_t b; CHECK(param_desc(j, &b));
            CHECK(a.id != b.id);
            CHECK(strcmp(a.name, b.name) != 0);
        }
    }
}

static void test_desc_defaults_match_settings(void) {
    settings_t s; settings_defaults(&s);
    for (uint16_t i = 0; i < param_count(); i++) {
        param_desc_t d; CHECK(param_desc(i, &d));
        int32_t v = -12345;
        CHECK(param_get(&s, d.id, &v));
        CHECK_EQ(v, d.def);
        CHECK(d.min <= d.max);
        CHECK(d.def >= d.min && d.def <= d.max);
    }
}

static void test_get_set_roundtrip(void) {
    for (uint16_t i = 0; i < param_count(); i++) {
        param_desc_t d; CHECK(param_desc(i, &d));
        int32_t vals[2] = {d.min, d.max};
        for (int k = 0; k < 2; k++) {
            settings_t s; settings_defaults(&s);
            settings_t before = s;
            param_err_t e = param_set(&s, d.id, vals[k]);
            if (e == PARAM_OK) {
                int32_t v = 0;
                CHECK(param_get(&s, d.id, &v));
                CHECK_EQ(v, vals[k]);
            } else {
                CHECK_EQ(e, PARAM_INVALID_COMBO);
                CHECK(memcmp(&s, &before, sizeof s) == 0);
            }
        }
    }
}

static void test_set_out_of_range(void) {
    settings_t s; settings_defaults(&s);
    settings_t before = s;
    CHECK_EQ(param_set(&s, 10, 501), PARAM_OUT_OF_RANGE);
    CHECK_EQ(param_set(&s, 10, -501), PARAM_OUT_OF_RANGE);
    CHECK(memcmp(&s, &before, sizeof s) == 0);
}

static void test_set_unknown_id(void) {
    settings_t s; settings_defaults(&s);
    int32_t v;
    CHECK_EQ(param_set(&s, 8, 0), PARAM_BAD_ID);
    CHECK_EQ(param_set_raw(&s, 8, 0), PARAM_BAD_ID);
    CHECK(!param_get(&s, 8, &v));
    CHECK(!param_get(&s, 132, &v));
}

static void test_set_rejects_min_above_max(void) {
    settings_t s; settings_defaults(&s);
    CHECK_EQ(param_set(&s, 11, 1900), PARAM_OK);   /* steer.min, max varsayilan 2000 */
    CHECK_EQ(param_set(&s, 12, 1800), PARAM_INVALID_COMBO);
    CHECK_EQ(s.steer.max_us, 2000);
    CHECK_EQ(s.steer.min_us, 1900);
}

static void test_set_rejects_throttle_range_without_neutral(void) {
    settings_t s; settings_defaults(&s);
    CHECK_EQ(param_set(&s, 21, 1500), PARAM_INVALID_COMBO); /* thr.min */
    CHECK_EQ(param_set(&s, 21, 1600), PARAM_INVALID_COMBO);
    CHECK_EQ(param_set(&s, 22, 1500), PARAM_INVALID_COMBO); /* thr.max */
    CHECK_EQ(param_set(&s, 22, 1400), PARAM_INVALID_COMBO);
    CHECK_EQ(s.thr.min_us, THROTTLE_MIN_US);
    CHECK_EQ(s.thr.max_us, THROTTLE_MAX_US);
    CHECK_EQ(param_set(&s, 21, 1499), PARAM_OK);
    CHECK_EQ(param_set(&s, 22, 1501), PARAM_OK);
}

static void test_set_raw_skips_combo_check(void) {
    settings_t s; settings_defaults(&s);
    s.steer.max_us = 1800;
    CHECK_EQ(param_set(&s, 11, 1900), PARAM_INVALID_COMBO);
    CHECK_EQ(s.steer.min_us, STEER_MIN_US);
    CHECK_EQ(param_set_raw(&s, 11, 1900), PARAM_OK);
    CHECK_EQ(s.steer.min_us, 1900);
    CHECK(!settings_validate(&s));
    CHECK_EQ(param_set_raw(&s, 12, 1000), PARAM_OK);
    CHECK_EQ(param_set_raw(&s, 10, 501), PARAM_OUT_OF_RANGE);
    CHECK_EQ(s.steer.trim_us, STEER_TRIM_US);
}

static void test_role_id_mapping(void) {
    settings_t s; settings_defaults(&s);
    CHECK_EQ(param_set(&s, 100 + 2 * 8 + 3, 2), PARAM_OK);
    CHECK_EQ(s.led_role[2][3], ROLE_BOTH);
    int32_t v = 0;
    CHECK(param_get(&s, 100 + 2 * 8 + 3, &v));
    CHECK_EQ(v, 2);
    CHECK_EQ(param_set(&s, 100, 3), PARAM_OUT_OF_RANGE);
}

static void test_rgb_roundtrip(void) {
    settings_t s; settings_defaults(&s);
    CHECK_EQ(param_set(&s, 74, 0x0000FF), PARAM_OK);
    CHECK_EQ(s.color_brake.r, 0);
    CHECK_EQ(s.color_brake.g, 0);
    CHECK_EQ(s.color_brake.b, 255);
    CHECK_EQ(param_set(&s, 74, 0x1000000), PARAM_OUT_OF_RANGE);
    int32_t v = 0;
    CHECK(param_get(&s, 74, &v));
    CHECK_EQ(v, 0x0000FF);
}

static void test_bool_rejects_2(void) {
    settings_t s; settings_defaults(&s);
    CHECK_EQ(param_set(&s, 13, 2), PARAM_OUT_OF_RANGE);
    CHECK_EQ(param_set(&s, 13, 1), PARAM_OK);
    CHECK(s.steer.reverse);
}

/* Altın tablo: plandaki parametre tablosundan elle türetildi (kodun kendisinden değil).
 * Kimlik, tip, ad, min ya da max kayarsa (bilgisayar tarafı ve kayıtlı ayarlar bozulur) bu test kırılır. */
typedef struct {
    uint16_t id;
    param_type_t type;
    const char *name;
    int32_t min, max;
} golden_t;

static const golden_t golden[] = {
    {  1, PT_U8,   "ch.steer",                  0, 15},
    {  2, PT_U8,   "ch.throttle",               0, 15},
    {  3, PT_U8,   "ch.lights",                 0, 15},
    {  4, PT_U8,   "ch.turn",                   0, 15},
    {  5, PT_U8,   "ch.gimbal1",                0, 15},
    {  6, PT_U8,   "ch.gimbal2",                0, 15},
    {  7, PT_U8,   "ch.arm",                    0, 16},
    { 10, PT_I16,  "steer.trim",             -500, 500},
    { 11, PT_U16,  "steer.min",              1000, 2000},
    { 12, PT_U16,  "steer.max",              1000, 2000},
    { 13, PT_BOOL, "steer.reverse",             0, 1},
    { 20, PT_I16,  "thr.trim",               -500, 500},
    { 21, PT_U16,  "thr.min",                1000, 2000},
    { 22, PT_U16,  "thr.max",                1000, 2000},
    { 23, PT_BOOL, "thr.reverse",               0, 1},
    { 24, PT_U8,   "thr.fwd_pct",               0, 100},
    { 25, PT_U8,   "thr.rev_pct",               0, 100},
    { 30, PT_BOOL, "gimbal1.enabled",           0, 1},
    { 31, PT_I16,  "gimbal1.trim",           -500, 500},
    { 32, PT_U16,  "gimbal1.min",            1000, 2000},
    { 33, PT_U16,  "gimbal1.max",            1000, 2000},
    { 34, PT_BOOL, "gimbal1.reverse",           0, 1},
    { 40, PT_BOOL, "gimbal2.enabled",           0, 1},
    { 41, PT_I16,  "gimbal2.trim",           -500, 500},
    { 42, PT_U16,  "gimbal2.min",            1000, 2000},
    { 43, PT_U16,  "gimbal2.max",            1000, 2000},
    { 44, PT_BOOL, "gimbal2.reverse",           0, 1},
    { 50, PT_U16,  "safety.arm_deadband",      10, 200},
    { 51, PT_U16,  "safety.failsafe_ms",       20, 1000},
    { 52, PT_U8,   "safety.link_frames",        1, 10},
    { 60, PT_U16,  "switch.low",             1000, 2000},
    { 61, PT_U16,  "switch.high",            1000, 2000},
    { 70, PT_U8,   "led.brightness",            0, 100},
    { 71, PT_U16,  "led.blink_ms",            100, 2000},
    { 72, PT_RGB,  "led.color.white",           0, 0xFFFFFF},
    { 73, PT_RGB,  "led.color.park",            0, 0xFFFFFF},
    { 74, PT_RGB,  "led.color.brake",           0, 0xFFFFFF},
    { 75, PT_RGB,  "led.color.amber",           0, 0xFFFFFF},
    { 80, PT_U8,   "led.count.fl",              0, 8},
    { 81, PT_U8,   "led.count.fr",              0, 8},
    { 82, PT_U8,   "led.count.rl",              0, 8},
    { 83, PT_U8,   "led.count.rr",              0, 8},
    { 90, PT_U8,   "fan.duty",                  0, 100},
    { 91, PT_U8,   "fan.mode",                  0, 1},
    { 92, PT_BOOL, "fan.reverse",               0, 1},
    { 93, PT_U16,  "fan.stop_us",             500, 2500},
    { 94, PT_U16,  "fan.span_us",               0, 1000},
    { 95, PT_U8,   "telemetry.rate_hz",         0, 50},
    { 96, PT_U8,   "rx.protocol",               0, 2},
    { 97, PT_BOOL, "batt.enabled",              0, 1},
    { 98, PT_U16,  "batt.ratio",              100, 2000},
    {100, PT_U8,   "led.role.fl.0",             0, 2},
    {101, PT_U8,   "led.role.fl.1",             0, 2},
    {102, PT_U8,   "led.role.fl.2",             0, 2},
    {103, PT_U8,   "led.role.fl.3",             0, 2},
    {104, PT_U8,   "led.role.fl.4",             0, 2},
    {105, PT_U8,   "led.role.fl.5",             0, 2},
    {106, PT_U8,   "led.role.fl.6",             0, 2},
    {107, PT_U8,   "led.role.fl.7",             0, 2},
    {108, PT_U8,   "led.role.fr.0",             0, 2},
    {109, PT_U8,   "led.role.fr.1",             0, 2},
    {110, PT_U8,   "led.role.fr.2",             0, 2},
    {111, PT_U8,   "led.role.fr.3",             0, 2},
    {112, PT_U8,   "led.role.fr.4",             0, 2},
    {113, PT_U8,   "led.role.fr.5",             0, 2},
    {114, PT_U8,   "led.role.fr.6",             0, 2},
    {115, PT_U8,   "led.role.fr.7",             0, 2},
    {116, PT_U8,   "led.role.rl.0",             0, 2},
    {117, PT_U8,   "led.role.rl.1",             0, 2},
    {118, PT_U8,   "led.role.rl.2",             0, 2},
    {119, PT_U8,   "led.role.rl.3",             0, 2},
    {120, PT_U8,   "led.role.rl.4",             0, 2},
    {121, PT_U8,   "led.role.rl.5",             0, 2},
    {122, PT_U8,   "led.role.rl.6",             0, 2},
    {123, PT_U8,   "led.role.rl.7",             0, 2},
    {124, PT_U8,   "led.role.rr.0",             0, 2},
    {125, PT_U8,   "led.role.rr.1",             0, 2},
    {126, PT_U8,   "led.role.rr.2",             0, 2},
    {127, PT_U8,   "led.role.rr.3",             0, 2},
    {128, PT_U8,   "led.role.rr.4",             0, 2},
    {129, PT_U8,   "led.role.rr.5",             0, 2},
    {130, PT_U8,   "led.role.rr.6",             0, 2},
    {131, PT_U8,   "led.role.rr.7",             0, 2},
};

static void test_golden_param_table(void) {
    CHECK_EQ(sizeof golden / sizeof golden[0], 83);
    CHECK_EQ(param_count(), sizeof golden / sizeof golden[0]);
    for (uint16_t i = 0; i < sizeof golden / sizeof golden[0]; i++) {
        param_desc_t d;
        if (!param_desc(i, &d)) { CHECK(!"param_desc eksik"); continue; }
        const golden_t *g = &golden[i];
        if (d.id != g->id || d.type != g->type || strcmp(d.name, g->name) != 0 || d.min != g->min || d.max != g->max) {
            printf("index %u: got (%u, %d, %s, %ld, %ld) expected (%u, %d, %s, %ld, %ld)\n", (unsigned)i,
                   (unsigned)d.id, (int)d.type, d.name, (long)d.min, (long)d.max,
                   (unsigned)g->id, (int)g->type, g->name, (long)g->min, (long)g->max);
            failures++;
        }
    }
}

int main(void) {
    RUN(test_count_is_83);
    RUN(test_ids_unique_and_names_unique);
    RUN(test_desc_defaults_match_settings);
    RUN(test_get_set_roundtrip);
    RUN(test_set_out_of_range);
    RUN(test_set_unknown_id);
    RUN(test_set_rejects_min_above_max);
    RUN(test_set_rejects_throttle_range_without_neutral);
    RUN(test_set_raw_skips_combo_check);
    RUN(test_role_id_mapping);
    RUN(test_rgb_roundtrip);
    RUN(test_bool_rejects_2);
    RUN(test_golden_param_table);
    return TEST_RESULT();
}
