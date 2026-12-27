#ifndef PROTO_H
#define PROTO_H
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include "control.h"
#include "frame.h"
#include "sbus.h"
#include "settings.h"

#define PROTO_TXQ_SIZE 2048
#define PROTO_CONFIG_TIMEOUT_MS 3000
#define PROTO_STATUS_MIN_FREE 256
#define PROTO_STATUS_LEN 68

/* Ring buffer; head = write index, tail = read index (both < PROTO_TXQ_SIZE). One byte stays unused. */
typedef struct {
    uint8_t buf[PROTO_TXQ_SIZE];
    uint16_t head, tail;
} proto_txq_t;

/* Copies up to max pending bytes to out and consumes them. */
size_t proto_txq_pop(proto_txq_t *q, uint8_t *out, size_t max);
size_t proto_txq_free(const proto_txq_t *q);

typedef enum { PROTO_ACT_NONE, PROTO_ACT_SAVE, PROTO_ACT_REBOOT, PROTO_ACT_BOOTSEL } proto_action_t;

typedef struct {
    settings_t *cfg;
    const char *fw_version;
    const char *board;
    uint8_t reset_reason;
    bool defaults_loaded;
    bool unsaved;
    bool config_mode;
    uint32_t last_rx_ms;
    int16_t session_rate_hz; /* -1 = use cfg->telemetry_hz */
    uint32_t next_status_ms;
    uint8_t pending_seq;
    proto_action_t pending;
    proto_txq_t tx;
} proto_t;

typedef struct {
    const sbus_frame_t *frame;
    const control_out_t *out;
    bool armed;
    uint16_t loop_max_us;
    uint16_t rx_crc_errors;
    uint32_t sbus_bytes;  /* SBUS tanı: sağlam bayt */
    uint32_t sbus_errors; /*   parite/çerçeve hatasıyla atılan bayt */
    uint32_t sbus_frames; /*   geçerli paket */
    uint8_t rx_status;    /* 0 sinyal yok/aranıyor, 1 SBUS, 2 iBUS */
    uint16_t batt_mv;     /* 0: ölçüm kapalı */
    int16_t temp_dc;      /* kart sıcaklığı, 0,1 °C */
} proto_status_in_t;

void proto_init(proto_t *p, settings_t *cfg, const char *fw_version, const char *board,
                uint8_t reset_reason, bool defaults_loaded);
/* Handles one valid frame. SAVE/REBOOT/BOOTSEL return an action for the caller to perform. */
proto_action_t proto_handle(proto_t *p, const frame_t *f, uint32_t now_ms, bool armed,
                            uint16_t throttle_us);
/* SAVE: queues ACK (ok) or NACK(FLASH_FAIL). REBOOT/BOOTSEL: caller does not call this. */
void proto_action_done(proto_t *p, bool ok);
void proto_tick(proto_t *p, uint32_t now_ms, bool usb_connected, const proto_status_in_t *st);

#endif
