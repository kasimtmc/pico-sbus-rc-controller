#ifndef HW_IBUS_SENS_H
#define HW_IBUS_SENS_H
/* iBUS sensör hattı (GP0, PIO1). Alıcının sorgularına kesmede cevap verir; değerler ana
 * döngüden hw_ibus_sens_set ile güncellenir. */
#include <stdint.h>
#include "ibus_sensor.h"

#define IBUS_SENS_MAX 2

void hw_ibus_sens_init(void);
/* Bildirilen sensörler (adres 1'den başlayarak). n en çok IBUS_SENS_MAX. */
void hw_ibus_sens_set(const ibus_sensor_t *sensors, uint8_t n);

#endif
