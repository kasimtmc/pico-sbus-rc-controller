#include "rxsel.h"

static rx_proto_t fixed_proto(uint8_t mode) {
    return mode == RX_MODE_IBUS ? RX_PROTO_IBUS : RX_PROTO_SBUS;
}

void rx_select_init(rx_select_t *s, uint8_t mode, uint32_t now_ms) {
    *s = (rx_select_t){
        .mode = mode, .proto = fixed_proto(mode), .locked = false, .have_frame = false,
        .since_ms = now_ms, .last_frame_ms = now_ms,
    };
}

bool rx_select_update(rx_select_t *s, uint8_t mode, uint32_t now_ms, bool got_frame) {
    if (mode != s->mode) {
        rx_proto_t before = s->proto;
        s->mode = mode;
        s->locked = false;
        s->since_ms = now_ms;
        if (mode != RX_MODE_AUTO) s->proto = fixed_proto(mode);
        return s->proto != before;
    }
    if (got_frame) {
        s->locked = true;
        s->have_frame = true;
        s->last_frame_ms = now_ms;
        return false;
    }
    if (mode != RX_MODE_AUTO) return false;
    if (s->locked) {
        if ((uint32_t)(now_ms - s->last_frame_ms) > RX_UNLOCK_MS) {
            s->locked = false;
            s->since_ms = now_ms; /* aynı protokolde bir pencere daha, sonra sırayla */
        }
        return false;
    }
    if ((uint32_t)(now_ms - s->since_ms) >= RX_SCAN_MS) {
        s->proto = s->proto == RX_PROTO_SBUS ? RX_PROTO_IBUS : RX_PROTO_SBUS;
        s->since_ms = now_ms;
        return true;
    }
    return false;
}

uint8_t rx_select_status(const rx_select_t *s, uint32_t now_ms) {
    if (s->have_frame && (uint32_t)(now_ms - s->last_frame_ms) <= RX_SIGNAL_MS) return (uint8_t)s->proto;
    return RX_STATUS_SEARCHING;
}
