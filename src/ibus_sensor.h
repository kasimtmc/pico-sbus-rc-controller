#ifndef IBUS_SENSOR_H
#define IBUS_SENSOR_H
/* iBUS sensör hattı (alıcının SENS portu, tek kablo, 115200 8N1). Alıcı 4 baytlık sorgu
 * gönderir: [0x04, komut|adres, sağlama(2)]; sağlama = 0xFFFF - önceki baytlar, LE. Adres 0
 * alıcının kendisidir; sensörler 1'den başlar. Komutlar: bul (sorgu aynen geri), tip
 * ([0x06, 0x9n, tip, 2, sağlama]) ve ölçüm ([0x06, 0xAn, değer(2), sağlama]). */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#define IBUS_CMD_DISCOVER 0x80
#define IBUS_CMD_TYPE 0x90
#define IBUS_CMD_MEASURE 0xA0

#define IBUS_SENS_TEMP 0x01 /* 0,1 °C + 400 */
#define IBUS_SENS_EXTV 0x03 /* 0,01 V */

typedef struct {
    uint8_t type;
    uint16_t value;
} ibus_sensor_t;

typedef struct {
    uint8_t buf[4];
    uint8_t idx;
} ibus_sens_parser_t;

void ibus_sens_parser_init(ibus_sens_parser_t *p);
/* Bir bayt verir; sağlamalı tam sorgu gelince true ve req dolu. */
bool ibus_sens_parser_feed(ibus_sens_parser_t *p, uint8_t byte, uint8_t req[4]);
/* Sorgunun cevabı out'a (en çok 6 bayt); cevap yoksa (bilinmeyen adres/komut) 0. sensors[i]
 * adres i+1'dedir. */
size_t ibus_sens_reply(const uint8_t req[4], const ibus_sensor_t *sensors, uint8_t n, uint8_t out[6]);

uint16_t ibus_temp_value(int16_t deci_c);
uint16_t ibus_extv_value(uint32_t mv);

#endif
