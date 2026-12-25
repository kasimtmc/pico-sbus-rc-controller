#ifndef SBUS_H
#define SBUS_H
#include <stdbool.h>
#include <stdint.h>

#define SBUS_FRAME_LEN 25
#define SBUS_NUM_CH 16

typedef struct {
    uint16_t ch[SBUS_NUM_CH];
    bool frame_lost;
    bool failsafe;
} sbus_frame_t;

typedef struct {
    uint8_t buf[SBUS_FRAME_LEN];
    uint8_t idx;
    uint32_t last_byte_us;
    bool synced; /* son bayttan önce >SBUS_GAP_US boşluk görüldü: başlık kabul edilebilir */
} sbus_parser_t;

bool sbus_decode(const uint8_t buf[SBUS_FRAME_LEN], sbus_frame_t *out);
void sbus_parser_init(sbus_parser_t *p);
bool sbus_parser_feed(sbus_parser_t *p, uint8_t byte, uint32_t now_us, sbus_frame_t *out);

#endif
