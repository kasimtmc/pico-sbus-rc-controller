#include "hw_ibus_sens.h"
#include "config.h"
#include "hardware/gpio.h"
#include "hardware/irq.h"
#include "hardware/pio.h"
#include "hardware/sync.h"
#include "ibus_sens.pio.h"

#define SENS_PIO pio1
#define SM_TX 0
#define SM_RX 1

static ibus_sens_parser_t parser;
static ibus_sensor_t table[IBUS_SENS_MAX];
static volatile uint8_t table_n;
static uint8_t echo_skip; /* kendi gönderdiğimiz baytlar aynı pinden geri okunur */

static void on_rx(void) {
    while (!pio_sm_is_rx_fifo_empty(SENS_PIO, SM_RX)) {
        uint8_t b = (uint8_t)(pio_sm_get(SENS_PIO, SM_RX) >> 24);
        if (echo_skip) {
            echo_skip--;
            continue;
        }
        uint8_t req[4], out[6];
        if (!ibus_sens_parser_feed(&parser, b, req)) continue;
        size_t n = ibus_sens_reply(req, table, table_n, out);
        for (size_t i = 0; i < n; i++) pio_sm_put(SENS_PIO, SM_TX, (uint8_t)~out[i]);
        echo_skip = (uint8_t)n;
    }
}

void hw_ibus_sens_init(void) {
    ibus_sens_parser_init(&parser);
    gpio_pull_up(PIN_IBUS_SENS);
    pio_gpio_init(SENS_PIO, PIN_IBUS_SENS);
    pio_sm_claim(SENS_PIO, SM_TX);
    pio_sm_claim(SENS_PIO, SM_RX);
    ibus_od_tx_program_init(SENS_PIO, SM_TX, pio_add_program(SENS_PIO, &ibus_od_tx_program), PIN_IBUS_SENS);
    ibus_rx_program_init(SENS_PIO, SM_RX, pio_add_program(SENS_PIO, &ibus_rx_program), PIN_IBUS_SENS);
    pio_set_irq0_source_enabled(SENS_PIO, pis_sm1_rx_fifo_not_empty, true);
    irq_set_exclusive_handler(PIO1_IRQ_0, on_rx);
    irq_set_enabled(PIO1_IRQ_0, true);
}

void hw_ibus_sens_set(const ibus_sensor_t *sensors, uint8_t n) {
    if (n > IBUS_SENS_MAX) n = IBUS_SENS_MAX;
    uint32_t s = save_and_disable_interrupts();
    for (uint8_t i = 0; i < n; i++) table[i] = sensors[i];
    table_n = n;
    restore_interrupts(s);
}
