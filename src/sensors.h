#ifndef SENSORS_H
#define SENSORS_H
/* ADC okumalarının çevrimi (12 bit, 3,3 V referans). Donanım okuması main.c'de. */
#include <stdbool.h>
#include <stdint.h>

/* Pil voltajı (mV): GP26 ham değeri ve bölücü oranı ×100. 65535'te doyar. */
uint16_t batt_mv(uint16_t raw, uint16_t ratio_x100);
/* RP2350 iç sıcaklık sensörü → 0,1 °C (27 °C'de 0,706 V, −1,721 mV/°C). */
int16_t temp_dc(uint16_t raw);

/* Pil ölçümü için üstel ortalama (α = 1/8): motor akımındaki sıçramaları yumuşatır. */
typedef struct {
    int32_t acc; /* mV × 16 */
    bool primed;
} batt_filter_t;

void batt_filter_init(batt_filter_t *f);
uint16_t batt_filter_add(batt_filter_t *f, uint16_t mv);

#endif
