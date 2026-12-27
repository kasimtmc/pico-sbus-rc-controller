#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include "check.h"
#include "ibus_sensor.h"

static uint16_t chk(const uint8_t *b, int n) {
    uint16_t s = 0xFFFF;
    for (int i = 0; i < n; i++) s = (uint16_t)(s - b[i]);
    return s;
}

static void req(uint8_t cmd, uint8_t addr, uint8_t out[4]) {
    out[0] = 0x04;
    out[1] = (uint8_t)(cmd | addr);
    uint16_t c = chk(out, 2);
    out[2] = (uint8_t)c;
    out[3] = (uint8_t)(c >> 8);
}

static const ibus_sensor_t SENSORS[2] = {
    {IBUS_SENS_EXTV, 742},  /* 7,42 V */
    {IBUS_SENS_TEMP, 751},  /* 35,1 °C */
};

static void test_discover_echoes_known_addresses(void) {
    uint8_t r[4], out[8];
    req(IBUS_CMD_DISCOVER, 1, r);
    CHECK_EQ(ibus_sens_reply(r, SENSORS, 2, out), 4);
    CHECK(memcmp(out, r, 4) == 0);
    req(IBUS_CMD_DISCOVER, 2, r);
    CHECK_EQ(ibus_sens_reply(r, SENSORS, 2, out), 4);
    req(IBUS_CMD_DISCOVER, 3, r);
    CHECK_EQ(ibus_sens_reply(r, SENSORS, 2, out), 0); /* bu adreste sensör yok: sessiz */
    req(IBUS_CMD_DISCOVER, 0, r);
    CHECK_EQ(ibus_sens_reply(r, SENSORS, 2, out), 0); /* 0 alıcının kendisi */
}

static void test_type_reply(void) {
    uint8_t r[4], out[8];
    req(IBUS_CMD_TYPE, 1, r);
    CHECK_EQ(ibus_sens_reply(r, SENSORS, 2, out), 6);
    CHECK_EQ(out[0], 0x06);
    CHECK_EQ(out[1], 0x91);
    CHECK_EQ(out[2], IBUS_SENS_EXTV);
    CHECK_EQ(out[3], 0x02);
    CHECK_EQ(out[4] | out[5] << 8, chk(out, 4));
}

static void test_measurement_reply(void) {
    uint8_t r[4], out[8];
    req(IBUS_CMD_MEASURE, 2, r);
    CHECK_EQ(ibus_sens_reply(r, SENSORS, 2, out), 6);
    CHECK_EQ(out[0], 0x06);
    CHECK_EQ(out[1], 0xA2);
    CHECK_EQ(out[2] | out[3] << 8, 751);
    CHECK_EQ(out[4] | out[5] << 8, chk(out, 4));
}

static void test_value_encodings(void) {
    CHECK_EQ(ibus_temp_value(351), 751);   /* 0,1 °C + 400 */
    CHECK_EQ(ibus_temp_value(-100), 300);
    CHECK_EQ(ibus_extv_value(7420), 742);  /* mV → 0,01 V */
    CHECK_EQ(ibus_extv_value(12345), 1235);
}

static void test_parser_collects_valid_requests_only(void) {
    ibus_sens_parser_t p; ibus_sens_parser_init(&p);
    uint8_t r[4], got[4];
    req(IBUS_CMD_MEASURE, 1, r);
    uint8_t stream[12] = {0x55, 0x04, 0xA1, 0x00, 0x00}; /* bozuk sağlama */
    memcpy(stream + 5, r, 4);
    int n = 0;
    for (int i = 0; i < 9; i++) n += ibus_sens_parser_feed(&p, stream[i], got);
    CHECK_EQ(n, 1);
    CHECK(memcmp(got, r, 4) == 0);
}

int main(void) {
    RUN(test_discover_echoes_known_addresses);
    RUN(test_type_reply);
    RUN(test_measurement_reply);
    RUN(test_value_encodings);
    RUN(test_parser_collects_valid_requests_only);
    return TEST_RESULT();
}
