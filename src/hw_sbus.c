#include "hw_sbus.h"
#include "config.h"
#include "hardware/gpio.h"
#include "hardware/uart.h"

#define SBUS_UART uart1
#define UART_DR_ERROR_BITS 0xF00u /* OE | BE | PE | FE */

void hw_sbus_init(void) {
    uart_init(SBUS_UART, 100000);
    uart_set_format(SBUS_UART, 8, 2, UART_PARITY_EVEN);
    uart_set_hw_flow(SBUS_UART, false, false);
    uart_set_fifo_enabled(SBUS_UART, true);
    gpio_set_function(PIN_SBUS, GPIO_FUNC_UART);
    gpio_set_inover(PIN_SBUS, GPIO_OVERRIDE_INVERT); /* SBUS ters sinyal */
}

bool hw_sbus_read(uint8_t *byte) {
    while (uart_is_readable(SBUS_UART)) {
        uint32_t dr = uart_get_hw(SBUS_UART)->dr;
        if (dr & UART_DR_ERROR_BITS) {
            continue; /* parite/çerçeve hatalı baytı at */
        }
        *byte = (uint8_t)dr;
        return true;
    }
    return false;
}
