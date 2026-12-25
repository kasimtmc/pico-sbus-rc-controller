#ifndef HW_WS2812_H
#define HW_WS2812_H
#include <stdint.h>
#include "lights.h"
void hw_ws2812_init(void); /* pio0, köşe başına bir SM (0..3), 800 kHz */
/* Bloklamaz: TX FIFO'da yer yoksa bu turu atlar. */
void hw_ws2812_show(corner_t c, const rgb_t *px, uint8_t n);
#endif
