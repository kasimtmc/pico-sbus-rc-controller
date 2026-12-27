#include <stdint.h>
#include <stdbool.h>
#include "check.h"
#include "rxsel.h"

static void test_auto_starts_with_sbus_and_scans(void) {
    rx_select_t s; rx_select_init(&s, RX_MODE_AUTO, 0);
    CHECK_EQ(s.proto, RX_PROTO_SBUS);
    CHECK(!rx_select_update(&s, RX_MODE_AUTO, RX_SCAN_MS - 1, false));
    CHECK(rx_select_update(&s, RX_MODE_AUTO, RX_SCAN_MS, false)); /* değişti: donanım yeniden kurulur */
    CHECK_EQ(s.proto, RX_PROTO_IBUS);
    CHECK(rx_select_update(&s, RX_MODE_AUTO, 2 * RX_SCAN_MS, false));
    CHECK_EQ(s.proto, RX_PROTO_SBUS);
    CHECK_EQ(rx_select_status(&s, 2 * RX_SCAN_MS), RX_STATUS_SEARCHING);
}

static void test_auto_locks_on_frame_and_stays(void) {
    rx_select_t s; rx_select_init(&s, RX_MODE_AUTO, 0);
    rx_select_update(&s, RX_MODE_AUTO, RX_SCAN_MS, false); /* iBUS'a geçti */
    CHECK(!rx_select_update(&s, RX_MODE_AUTO, RX_SCAN_MS + 10, true));
    CHECK_EQ(rx_select_status(&s, RX_SCAN_MS + 10), RX_PROTO_IBUS);
    /* paketler sürdükçe tarama yok */
    for (uint32_t t = RX_SCAN_MS + 20; t < 10 * RX_SCAN_MS; t += 7) {
        CHECK(!rx_select_update(&s, RX_MODE_AUTO, t, true));
    }
    CHECK_EQ(s.proto, RX_PROTO_IBUS);
}

static void test_auto_keeps_lock_through_short_dropout(void) {
    rx_select_t s; rx_select_init(&s, RX_MODE_AUTO, 0);
    rx_select_update(&s, RX_MODE_AUTO, 10, true);
    CHECK(!rx_select_update(&s, RX_MODE_AUTO, 10 + RX_UNLOCK_MS, false)); /* sınırda hâlâ kilitli */
    CHECK_EQ(s.proto, RX_PROTO_SBUS);
    /* sinyal yokken durum "yok" ama protokol korunur */
    CHECK_EQ(rx_select_status(&s, 10 + RX_UNLOCK_MS), RX_STATUS_SEARCHING);
}

static void test_auto_rescans_after_long_loss(void) {
    rx_select_t s; rx_select_init(&s, RX_MODE_AUTO, 0);
    rx_select_update(&s, RX_MODE_AUTO, 10, true);
    uint32_t t = 10 + RX_UNLOCK_MS + 1;
    CHECK(!rx_select_update(&s, RX_MODE_AUTO, t, false)); /* kilit bırakılır, aynı protokolde bir pencere daha */
    CHECK(rx_select_update(&s, RX_MODE_AUTO, t + RX_SCAN_MS, false));
    CHECK_EQ(s.proto, RX_PROTO_IBUS);
}

static void test_fixed_modes_never_scan(void) {
    rx_select_t s; rx_select_init(&s, RX_MODE_IBUS, 0);
    CHECK_EQ(s.proto, RX_PROTO_IBUS);
    for (uint32_t t = 0; t < 20 * RX_SCAN_MS; t += 50) {
        CHECK(!rx_select_update(&s, RX_MODE_IBUS, t, false));
    }
    CHECK_EQ(s.proto, RX_PROTO_IBUS);
    rx_select_update(&s, RX_MODE_IBUS, 20 * RX_SCAN_MS, true);
    CHECK_EQ(rx_select_status(&s, 20 * RX_SCAN_MS), RX_PROTO_IBUS);
}

static void test_mode_change_at_run_time(void) {
    rx_select_t s; rx_select_init(&s, RX_MODE_AUTO, 0);
    rx_select_update(&s, RX_MODE_AUTO, 5, true);
    CHECK(rx_select_update(&s, RX_MODE_IBUS, 10, false)); /* ayar değişti: hemen iBUS */
    CHECK_EQ(s.proto, RX_PROTO_IBUS);
    CHECK(!rx_select_update(&s, RX_MODE_IBUS, 20, false));
    CHECK(rx_select_update(&s, RX_MODE_SBUS, 30, false));
    CHECK_EQ(s.proto, RX_PROTO_SBUS);
    CHECK(!rx_select_update(&s, RX_MODE_AUTO, 40, false)); /* otomatiğe dönüş: SBUS'tan taramaya devam */
    CHECK(rx_select_update(&s, RX_MODE_AUTO, 40 + RX_SCAN_MS, false));
}

int main(void) {
    RUN(test_auto_starts_with_sbus_and_scans);
    RUN(test_auto_locks_on_frame_and_stays);
    RUN(test_auto_keeps_lock_through_short_dropout);
    RUN(test_auto_rescans_after_long_loss);
    RUN(test_fixed_modes_never_scan);
    RUN(test_mode_change_at_run_time);
    return TEST_RESULT();
}
