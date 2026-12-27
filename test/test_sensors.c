#include <stdint.h>
#include "check.h"
#include "sensors.h"

static void test_batt_mv_from_adc(void) {
    CHECK_EQ(batt_mv(0, 500), 0);
    CHECK_EQ(batt_mv(4095, 500), 16500);       /* 3,3 V × 5 */
    CHECK_EQ(batt_mv(1842, 500), 7422);        /* ≈1,484 V × 5 ≈ 7,42 V */
    CHECK_EQ(batt_mv(4095, 2000), 65535);      /* taşma yerine doygunluk */
}

static void test_temp_from_adc(void) {
    /* RP2350 iç sensörü: 27 °C'de 0,706 V, −1,721 mV/°C */
    CHECK_EQ(temp_dc(876), 270);  /* 876 × 3,3/4095 ≈ 0,7059 V */
    int16_t hot = temp_dc(800);   /* ≈0,6447 V → ≈62,6 °C */
    CHECK(hot > 620 && hot < 632);
}

static void test_batt_filter_smooths(void) {
    batt_filter_t f; batt_filter_init(&f);
    CHECK_EQ(batt_filter_add(&f, 7400), 7400); /* ilk ölçüm doğrudan */
    uint16_t v = batt_filter_add(&f, 8400);
    CHECK(v > 7400 && v < 7700);               /* tek sıçrama yumuşatılır */
    for (int i = 0; i < 100; i++) v = batt_filter_add(&f, 8400);
    CHECK(v >= 8390 && v <= 8400);             /* sonunda yakalar */
}

int main(void) {
    RUN(test_batt_mv_from_adc);
    RUN(test_temp_from_adc);
    RUN(test_batt_filter_smooths);
    return TEST_RESULT();
}
