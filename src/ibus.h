#ifndef IBUS_H
#define IBUS_H
/* FlySky iBUS servo paketi: 115200 8N1 (ters değil), 32 bayt: 0x20 0x40, 14 kanal (µs, LE),
 * sağlama toplamı (0xFFFF - ilk 30 baytın toplamı, LE). Kanallar SBUS ölçeğine çevrilir; böylece
 * denetim ve arayüz alıcı türünden bağımsız kalır. iBUS'ta failsafe bayrağı yoktur. */
#include <stdbool.h>
#include <stdint.h>
#include "sbus.h"

#define IBUS_FRAME_LEN 32
#define IBUS_NUM_CH 14

typedef struct {
    uint8_t buf[IBUS_FRAME_LEN];
    uint8_t idx;
} ibus_parser_t;

/* µs (1000–2000, dışı kırpılır) → SBUS ham değeri (172–1811). */
uint16_t ibus_us_to_raw(uint16_t us);
bool ibus_decode(const uint8_t buf[IBUS_FRAME_LEN], sbus_frame_t *out);
void ibus_parser_init(ibus_parser_t *p);
/* Bir bayt verir; sağlam paket tamamlanınca true ve *out dolu. */
bool ibus_parser_feed(ibus_parser_t *p, uint8_t byte, sbus_frame_t *out);

#endif
