#include "hw_rx.h"
#include "config.h"
#include "hardware/gpio.h"
#include "hardware/uart.h"

#define RX_UART uart1
#define UART_DR_ERROR_BITS 0xF00u /* OE | BE | PE | FE */

static uint32_t n_ok, n_err;

void hw_rx_set_proto(rx_proto_t proto) {
    if (proto == RX_PROTO_IBUS) {
        uart_init(RX_UART, 115200);
        uart_set_format(RX_UART, 8, 1, UART_PARITY_NONE);
        gpio_set_inover(PIN_SBUS, GPIO_OVERRIDE_NORMAL);
    } else {
        uart_init(RX_UART, 100000);
        uart_set_format(RX_UART, 8, 2, UART_PARITY_EVEN);
        gpio_set_inover(PIN_SBUS, GPIO_OVERRIDE_INVERT); /* SBUS ters sinyal */
    }
    uart_set_hw_flow(RX_UART, false, false);
    uart_set_fifo_enabled(RX_UART, true);
    while (uart_is_readable(RX_UART)) (void)uart_get_hw(RX_UART)->dr;
}

void hw_rx_init(rx_proto_t proto) {
    gpio_set_function(PIN_SBUS, GPIO_FUNC_UART);
    hw_rx_set_proto(proto);
}

bool hw_rx_read(uint8_t *byte) {
    while (uart_is_readable(RX_UART)) {
        uint32_t dr = uart_get_hw(RX_UART)->dr;
        if (dr & UART_DR_ERROR_BITS) {
            n_err++;
            continue; /* parite/çerçeve hatalı baytı at */
        }
        n_ok++;
        *byte = (uint8_t)dr;
        return true;
    }
    return false;
}

void hw_rx_counts(uint32_t *ok, uint32_t *err) {
    *ok = n_ok;
    *err = n_err;
}
