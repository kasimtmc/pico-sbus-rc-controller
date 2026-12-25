#include "hw_ws2812.h"
#include "config.h"
#include "hardware/pio.h"
#include "ws2812.pio.h"

#define WS_PIO pio0
#define WS_FREQ 800000.0f
#define TX_FIFO_DEPTH 8 /* birleştirilmiş TX FIFO */

static const uint corner_pins[CORNER_COUNT] = PIN_LED_CORNER;

_Static_assert(CORNER_MAX_LEDS <= TX_FIFO_DEPTH, "Köşe başına LED sayısı FIFO derinliğini aşmamalı (bloklamama)");

void hw_ws2812_init(void) {
    uint offset = pio_add_program(WS_PIO, &ws2812_program);
    for (uint c = 0; c < CORNER_COUNT; c++) {
        pio_sm_claim(WS_PIO, c);
        ws2812_program_init(WS_PIO, c, offset, corner_pins[c], WS_FREQ);
    }
}

void hw_ws2812_show(corner_t c, const rgb_t *px, uint8_t n) {
    uint sm = (uint)c;
    if (TX_FIFO_DEPTH - pio_sm_get_tx_fifo_level(WS_PIO, sm) < n) {
        return;
    }
    for (uint8_t i = 0; i < n; i++) {
        uint32_t grb = ((uint32_t)px[i].g << 16) | ((uint32_t)px[i].r << 8) | px[i].b;
        pio_sm_put(WS_PIO, sm, grb << 8);
    }
}
