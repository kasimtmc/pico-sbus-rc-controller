#ifndef FRAME_H
#define FRAME_H
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#define FRAME_MAX_PAYLOAD 512
/* Raw frame: type, seq, payload, crc16 (little-endian). */
#define FRAME_MIN_RAW 4
#define FRAME_MAX_RAW (FRAME_MAX_PAYLOAD + 4)
/* Largest COBS-encoded raw frame, without the 0x00 terminator. */
#define FRAME_MAX_COBS (FRAME_MAX_RAW + FRAME_MAX_RAW / 254 + 1)

typedef struct {
    uint8_t type, seq;
    uint16_t len;
    uint8_t payload[FRAME_MAX_PAYLOAD];
} frame_t;

typedef struct {
    uint8_t buf[FRAME_MAX_COBS + 1];
    uint16_t len;
    bool overflow;
    uint16_t errors;
} frame_rx_t;

/* Encode a frame (COBS + 0x00 terminator) into out. Returns the number of bytes
 * written, or 0 if payload is too long or cap is too small. */
size_t frame_encode(uint8_t type, uint8_t seq, const uint8_t *payload, size_t len,
                    uint8_t *out, size_t cap);

void frame_rx_init(frame_rx_t *r);

/* Feed one received byte. Returns true and fills *out when a valid frame ends
 * with this byte. Invalid frames are dropped and counted in frame_rx_errors. */
bool frame_rx_feed(frame_rx_t *r, uint8_t b, frame_t *out);

uint16_t frame_rx_errors(const frame_rx_t *r);

#endif
