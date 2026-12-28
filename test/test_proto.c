#include <string.h>
#include "check.h"
#include "proto.h"

#define T_HELLO 0x01
#define T_DESC_GET 0x10
#define T_GET 0x11
#define T_SET 0x12
#define T_SAVE 0x13
#define T_RESET_DEF 0x14
#define T_RATE 0x15
#define T_ENTER 0x16
#define T_EXIT 0x17
#define T_PING 0x18
#define T_REBOOT 0x20
#define T_BOOTSEL 0x21
#define T_INFO 0x81
#define T_STATUS 0x82
#define T_DESC 0x90
#define T_VALUE 0x91
#define T_ACK 0xF0
#define T_NACK 0xF1

static settings_t cfg;
static proto_t p;
static sbus_frame_t sf;
static control_out_t co;
static proto_status_in_t st;

static void setup(void) {
    settings_defaults(&cfg);
    cfg.telemetry_hz = 0;
    proto_init(&p, &cfg, "0.2.0-test", "pico2", 0, false);
    memset(&sf, 0, sizeof sf);
    memset(&co, 0, sizeof co);
    co.link = LINK_OK;
    st = (proto_status_in_t){ .frame = &sf, .out = &co };
}

static frame_t mk(uint8_t type, uint8_t seq, const uint8_t *pl, uint16_t len) {
    frame_t f; memset(&f, 0, sizeof f);
    f.type = type; f.seq = seq; f.len = len;
    if (len) memcpy(f.payload, pl, len);
    return f;
}

static proto_action_t send(uint8_t type, uint8_t seq, const uint8_t *pl, uint16_t len, uint32_t now,
                           bool armed, uint16_t thr) {
    frame_t f = mk(type, seq, pl, len);
    return proto_handle(&p, &f, now, armed, thr);
}
static proto_action_t sendq(uint8_t type, uint8_t seq, const uint8_t *pl, uint16_t len, uint32_t now) {
    return send(type, seq, pl, len, now, false, 1500);
}

/* Decodes everything currently in the tx queue. */
#define MAXF 400
static frame_t got[MAXF];
static int drain(void) {
    uint8_t tmp[2048];
    size_t n = proto_txq_pop(&p.tx, tmp, sizeof tmp);
    frame_rx_t rx; frame_rx_init(&rx);
    int c = 0;
    for (size_t i = 0; i < n; i++)
        if (frame_rx_feed(&rx, tmp[i], &got[c < MAXF ? c : MAXF - 1])) c++;
    CHECK_EQ(frame_rx_errors(&rx), 0);
    return c;
}
static void expect_ack(uint8_t seq) {
    CHECK_EQ(drain(), 1);
    CHECK_EQ(got[0].type, T_ACK);
    CHECK_EQ(got[0].seq, seq);
    CHECK_EQ(got[0].len, 0);
}
static void expect_nack(uint8_t seq, uint8_t code) {
    CHECK_EQ(drain(), 1);
    CHECK_EQ(got[0].type, T_NACK);
    CHECK_EQ(got[0].seq, seq);
    CHECK_EQ(got[0].len, 1);
    CHECK_EQ(got[0].payload[0], code);
}
static void enter_config(uint32_t now) {
    sendq(T_ENTER, 1, NULL, 0, now);
    expect_ack(1);
    CHECK(p.config_mode);
}
static void set_pl(uint8_t *b, uint16_t id, int32_t v) {
    b[0] = id & 0xFF; b[1] = id >> 8;
    for (int i = 0; i < 4; i++) b[2 + i] = ((uint32_t)v >> (8 * i)) & 0xFF;
}
static int32_t rd32(const uint8_t *b) {
    return (int32_t)((uint32_t)b[0] | (uint32_t)b[1] << 8 | (uint32_t)b[2] << 16 | (uint32_t)b[3] << 24);
}

static void test_hello_returns_device_info(void) {
    setup();
    p.reset_reason = 1;
    sendq(T_HELLO, 7, NULL, 0, 0);
    CHECK_EQ(drain(), 1);
    CHECK_EQ(got[0].type, T_INFO);
    CHECK_EQ(got[0].seq, 7);
    const uint8_t *b = got[0].payload;
    CHECK_EQ(b[0], 1);
    CHECK_EQ(b[1], 0);
    CHECK_EQ(b[2] | b[3] << 8, 83);
    CHECK_EQ(rd32(b + 4), 0);
    CHECK_EQ(b[8], 1);
    CHECK_EQ(b[9], 10);
    CHECK(memcmp(b + 10, "0.2.0-test", 10) == 0);
    CHECK_EQ(b[20], 5);
    CHECK(memcmp(b + 21, "pico2", 5) == 0);
    CHECK_EQ(got[0].len, 26);
}

static void test_unknown_msg_nack(void) {
    setup();
    sendq(0x55, 9, NULL, 0, 0);
    expect_nack(9, 1);
}

static void test_bad_len_nack(void) {
    setup();
    uint8_t one = 1;
    sendq(T_GET, 3, &one, 1, 0);
    expect_nack(3, 2);
    sendq(T_PING, 4, &one, 1, 0);
    expect_nack(4, 2);
}

static void test_param_desc_and_get(void) {
    setup();
    uint8_t idx[2] = { 0, 0 };
    sendq(T_DESC_GET, 5, idx, 2, 0);
    CHECK_EQ(drain(), 1);
    CHECK_EQ(got[0].type, T_DESC);
    CHECK_EQ(got[0].seq, 5);
    const uint8_t *b = got[0].payload;
    CHECK_EQ(b[0] | b[1] << 8, 1);
    CHECK_EQ(b[2], 1);
    CHECK_EQ(rd32(b + 3), 0);
    CHECK_EQ(rd32(b + 7), 15);
    CHECK_EQ(rd32(b + 11), cfg.ch.steer);
    CHECK_EQ(b[15], 8);
    CHECK(memcmp(b + 16, "ch.steer", 8) == 0);
    CHECK_EQ(got[0].len, 24);

    idx[0] = 83;
    sendq(T_DESC_GET, 6, idx, 2, 0);
    expect_nack(6, 3);

    uint8_t id[2] = { 50, 0 };
    sendq(T_GET, 8, id, 2, 0);
    CHECK_EQ(drain(), 1);
    CHECK_EQ(got[0].type, T_VALUE);
    CHECK_EQ(got[0].len, 6);
    CHECK_EQ(got[0].payload[0], 50);
    CHECK_EQ(rd32(got[0].payload + 2), cfg.arm_deadband_us);

    id[0] = 200;
    sendq(T_GET, 9, id, 2, 0);
    expect_nack(9, 3);
}

static void test_set_outside_config_rejected(void) {
    setup();
    uint8_t b[6]; set_pl(b, 50, 80);
    uint16_t before = cfg.arm_deadband_us;
    sendq(T_SET, 2, b, 6, 0);
    expect_nack(2, 7);
    CHECK_EQ(cfg.arm_deadband_us, before);
    sendq(T_SAVE, 3, NULL, 0, 0); expect_nack(3, 7);
    sendq(T_RESET_DEF, 4, NULL, 0, 0); expect_nack(4, 7);
}

static void test_config_enter_disarmed_ok(void) {
    setup();
    CHECK(!p.config_mode);
    enter_config(100);
    CHECK_EQ(p.last_rx_ms, 100);
}

static void test_config_enter_armed_moving_rejected(void) {
    setup();
    send(T_ENTER, 4, NULL, 0, 0, true, 1700);
    expect_nack(4, 6);
    CHECK(!p.config_mode);
}

static void test_config_enter_armed_neutral_ok(void) {
    setup();
    cfg.arm_deadband_us = 50;
    send(T_ENTER, 4, NULL, 0, 0, true, 1520);
    expect_ack(4);
    CHECK(p.config_mode);
    /* CONFIG_EXIT */
    sendq(T_EXIT, 5, NULL, 0, 10);
    expect_ack(5);
    CHECK(!p.config_mode);
}

static void test_set_in_config_applies_and_marks_unsaved(void) {
    setup();
    enter_config(0);
    CHECK(!p.unsaved);
    uint8_t b[6]; set_pl(b, 50, 80);
    sendq(T_SET, 2, b, 6, 10);
    CHECK_EQ(drain(), 1);
    CHECK_EQ(got[0].type, T_VALUE);
    CHECK_EQ(rd32(got[0].payload + 2), 80);
    CHECK_EQ(cfg.arm_deadband_us, 80);
    CHECK(p.unsaved);
    set_pl(b, 50, 5);
    sendq(T_SET, 3, b, 6, 20);
    expect_nack(3, 4);
    CHECK_EQ(cfg.arm_deadband_us, 80);
    set_pl(b, 999, 5);
    sendq(T_SET, 4, b, 6, 20);
    expect_nack(4, 3);
}

static void test_set_invalid_combo_nack5(void) {
    setup();
    enter_config(0);
    uint8_t b[6];
    set_pl(b, 11, cfg.steer.max_us);   /* min == max is invalid */
    uint16_t before = cfg.steer.min_us;
    sendq(T_SET, 2, b, 6, 10);
    expect_nack(2, 5);
    CHECK_EQ(cfg.steer.min_us, before);
    CHECK(!p.unsaved);
}

static void test_save_returns_action_then_ack(void) {
    setup();
    p.defaults_loaded = true;
    enter_config(0);
    uint8_t b[6]; set_pl(b, 50, 80);
    sendq(T_SET, 2, b, 6, 10); drain();
    CHECK(p.unsaved);
    proto_action_t a = sendq(T_SAVE, 9, NULL, 0, 20);
    CHECK_EQ(a, PROTO_ACT_SAVE);
    CHECK_EQ(drain(), 0);
    proto_action_done(&p, true);
    expect_ack(9);
    CHECK(!p.unsaved);
    CHECK(!p.defaults_loaded);
}

static void test_save_flash_fail_nack8(void) {
    setup();
    p.defaults_loaded = true;
    enter_config(0);
    uint8_t b[6]; set_pl(b, 50, 80);
    sendq(T_SET, 2, b, 6, 10); drain();
    CHECK_EQ(sendq(T_SAVE, 9, NULL, 0, 20), PROTO_ACT_SAVE);
    proto_action_done(&p, false);
    expect_nack(9, 8);
    CHECK(p.unsaved);
    CHECK(p.defaults_loaded);
}

static void test_reset_defaults_in_config(void) {
    setup();
    enter_config(0);
    uint8_t b[6]; set_pl(b, 50, 80);
    sendq(T_SET, 2, b, 6, 10); drain();
    sendq(T_RESET_DEF, 3, NULL, 0, 20);
    expect_ack(3);
    settings_t d; settings_defaults(&d);
    CHECK_EQ(cfg.arm_deadband_us, d.arm_deadband_us);
    CHECK(p.unsaved);
}

static void test_config_timeout_exits(void) {
    setup();
    enter_config(1000);
    proto_tick(&p, 4000, true, &st);
    CHECK(p.config_mode);
    proto_tick(&p, 4001, true, &st);
    CHECK(!p.config_mode);
}

static void test_ping_keeps_config_alive(void) {
    setup();
    enter_config(0);
    for (uint32_t t = 2900; t <= 10000 + 2900; t += 2900) {
        proto_tick(&p, t - 1, true, &st);
        sendq(T_PING, 2, NULL, 0, t);
        proto_tick(&p, t, true, &st);
        expect_ack(2);
        CHECK(p.config_mode);
    }
}

static void test_disconnect_exits_config(void) {
    setup();
    enter_config(0);
    proto_tick(&p, 100, false, &st);
    CHECK(!p.config_mode);
}

static void test_status_rate_and_layout(void) {
    setup();
    cfg.telemetry_hz = 10;
    p.defaults_loaded = true;
    enter_config(0);
    for (int i = 0; i < 16; i++) sf.ch[i] = 172 + i;
    co.link = LINK_FAILSAFE; co.headlights = true; co.braking = true; co.turn = -1;
    co.steer_us = 1600; co.throttle_us = 1500; co.gimbal_us[0] = 1300; co.gimbal_us[1] = 1700;
    st.loop_max_us = 321; st.rx_crc_errors = 4; st.armed = false;
    st.sbus_bytes = 0x01020304u; st.sbus_errors = 77; st.sbus_frames = 9;
    st.rx_status = 2; st.batt_mv = 7420; st.temp_dc = -15;
    p.unsaved = true;
    int n = 0;
    frame_t first; memset(&first, 0, sizeof first);
    for (uint32_t t = 0; t < 1000; t++) {
        proto_tick(&p, t, true, &st);
        int c = drain();
        if (c && n == 0) first = got[0];
        n += c;
        for (int i = 0; i < c; i++) { CHECK_EQ(got[i].type, T_STATUS); CHECK_EQ(got[i].seq, 0); }
    }
    CHECK_EQ(n, 10);
    CHECK_EQ(first.len, 68);
    const uint8_t *b = first.payload;
    CHECK_EQ(rd32(b), 0);
    CHECK_EQ(b[4], 2);
    CHECK_EQ(b[5], 0x02 | 0x04 | 0x08 | 0x10 | 0x20);
    CHECK_EQ((int8_t)b[6], -1);
    CHECK_EQ(b[7] | b[8] << 8, 172);
    CHECK_EQ(b[7 + 30] | b[8 + 30] << 8, 187);
    CHECK_EQ(b[39] | b[40] << 8, 1600);
    CHECK_EQ(b[41] | b[42] << 8, 1500);
    CHECK_EQ(b[43] | b[44] << 8, 1300);
    CHECK_EQ(b[45] | b[46] << 8, 1700);
    CHECK_EQ(b[47] | b[48] << 8, 321);
    CHECK_EQ(b[49] | b[50] << 8, 4);
    CHECK_EQ(rd32(b + 51), 0x01020304u); /* SBUS tanı: sağlam bayt, hatalı bayt, geçerli paket */
    CHECK_EQ(rd32(b + 55), 77);
    CHECK_EQ(rd32(b + 59), 9);
    CHECK_EQ(b[63], 2);                       /* alıcı: iBUS */
    CHECK_EQ(b[64] | b[65] << 8, 7420);       /* pil mV */
    CHECK_EQ((int16_t)(b[66] | b[67] << 8), -15); /* kart sıcaklığı 0,1 °C */
    /* uptime of a later one */
    proto_tick(&p, 1000, true, &st);
    st.armed = true;
    proto_tick(&p, 1100, true, &st);
    CHECK_EQ(drain(), 2);
    CHECK_EQ(rd32(got[0].payload), 1000);
    CHECK_EQ(got[1].payload[5] & 1, 1);
}

static void test_telemetry_rate_session_override(void) {
    setup();
    cfg.telemetry_hz = 10;
    uint8_t hz = 0;
    sendq(T_RATE, 2, &hz, 1, 0);
    expect_ack(2);
    int n = 0;
    for (uint32_t t = 0; t < 1000; t++) { proto_tick(&p, t, true, &st); n += drain(); }
    CHECK_EQ(n, 0);
    hz = 51;
    sendq(T_RATE, 3, &hz, 1, 1000);
    expect_nack(3, 4);
    CHECK_EQ(p.session_rate_hz, 0);
    hz = 20;
    sendq(T_RATE, 4, &hz, 1, 1000);
    expect_ack(4);
    CHECK_EQ(p.session_rate_hz, 20);
    proto_tick(&p, 1001, false, &st);
    CHECK_EQ(p.session_rate_hz, -1);
    n = 0;
    for (uint32_t t = 2000; t < 3000; t++) { proto_tick(&p, t, true, &st); n += drain(); }
    CHECK_EQ(n, 10);
}

static void test_status_dropped_when_queue_full(void) {
    setup();
    cfg.telemetry_hz = 50;
    int guard = 0;
    while (proto_txq_free(&p.tx) >= 256 && guard++ < 1000) sendq(T_PING, 1, NULL, 0, 0);
    CHECK(proto_txq_free(&p.tx) < 256);
    size_t free_before = proto_txq_free(&p.tx);
    proto_tick(&p, 0, true, &st);
    proto_tick(&p, 100, true, &st);
    CHECK_EQ(proto_txq_free(&p.tx), free_before);
    /* A response that still fits is queued; once it no longer fits it is dropped whole. */
    while (proto_txq_free(&p.tx) >= 6) sendq(T_PING, 1, NULL, 0, 0);
    size_t f = proto_txq_free(&p.tx);
    sendq(T_HELLO, 2, NULL, 0, 0);
    CHECK_EQ(proto_txq_free(&p.tx), f);
    int c = drain();
    CHECK(c > 300);
    for (int i = 0; i < c; i++) CHECK_EQ(got[i].type, T_ACK);
    /* queue works again afterwards */
    sendq(T_PING, 5, NULL, 0, 0);
    expect_ack(5);
}

static void test_reboot_requires_config_and_acks(void) {
    setup();
    CHECK_EQ(sendq(T_REBOOT, 2, NULL, 0, 0), PROTO_ACT_NONE);
    expect_nack(2, 7);
    CHECK_EQ(sendq(T_BOOTSEL, 3, NULL, 0, 0), PROTO_ACT_NONE);
    expect_nack(3, 7);
    enter_config(0);
    CHECK_EQ(sendq(T_REBOOT, 4, NULL, 0, 10), PROTO_ACT_REBOOT);
    expect_ack(4);
    CHECK_EQ(sendq(T_BOOTSEL, 5, NULL, 0, 20), PROTO_ACT_BOOTSEL);
    expect_ack(5);
}

int main(void) {
    RUN(test_hello_returns_device_info);
    RUN(test_unknown_msg_nack);
    RUN(test_bad_len_nack);
    RUN(test_param_desc_and_get);
    RUN(test_set_outside_config_rejected);
    RUN(test_config_enter_disarmed_ok);
    RUN(test_config_enter_armed_moving_rejected);
    RUN(test_config_enter_armed_neutral_ok);
    RUN(test_set_in_config_applies_and_marks_unsaved);
    RUN(test_set_invalid_combo_nack5);
    RUN(test_save_returns_action_then_ack);
    RUN(test_save_flash_fail_nack8);
    RUN(test_reset_defaults_in_config);
    RUN(test_config_timeout_exits);
    RUN(test_ping_keeps_config_alive);
    RUN(test_disconnect_exits_config);
    RUN(test_status_rate_and_layout);
    RUN(test_telemetry_rate_session_override);
    RUN(test_status_dropped_when_queue_full);
    RUN(test_reboot_requires_config_and_acks);
    return TEST_RESULT();
}
