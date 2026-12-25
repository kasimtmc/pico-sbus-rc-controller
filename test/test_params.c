#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include "check.h"
#include "params.h"

static void test_count_is_75(void) {
    CHECK_EQ(param_count(), 75);
    param_desc_t d;
    CHECK(param_desc(74, &d));
    CHECK(!param_desc(75, &d));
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
    CHECK_EQ(param_set(&s, 7, 0), PARAM_BAD_ID);
    CHECK_EQ(param_set_raw(&s, 7, 0), PARAM_BAD_ID);
    CHECK(!param_get(&s, 7, &v));
    CHECK(!param_get(&s, 132, &v));
}

static void test_set_rejects_min_above_max(void) {
    settings_t s; settings_defaults(&s);
    CHECK_EQ(param_set(&s, 11, 1900), PARAM_OK);   /* steer.min, max varsayilan 2000 */
    CHECK_EQ(param_set(&s, 12, 1800), PARAM_INVALID_COMBO);
    CHECK_EQ(s.steer.max_us, 2000);
    CHECK_EQ(s.steer.min_us, 1900);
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

int main(void) {
    RUN(test_count_is_75);
    RUN(test_ids_unique_and_names_unique);
    RUN(test_desc_defaults_match_settings);
    RUN(test_get_set_roundtrip);
    RUN(test_set_out_of_range);
    RUN(test_set_unknown_id);
    RUN(test_set_rejects_min_above_max);
    RUN(test_set_raw_skips_combo_check);
    RUN(test_role_id_mapping);
    RUN(test_rgb_roundtrip);
    RUN(test_bool_rejects_2);
    return TEST_RESULT();
}
