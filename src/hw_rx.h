#ifndef HW_RX_H
#define HW_RX_H
/* Alıcı girişi (GP5, UART1). SBUS: 100000 8E2, ters sinyal. iBUS: 115200 8N1, düz sinyal. */
#include <stdbool.h>
#include <stdint.h>
#include "rxsel.h"
void hw_rx_init(rx_proto_t proto);
void hw_rx_set_proto(rx_proto_t proto); /* UART'ı yeniden kurar, FIFO'daki eski baytları atar */
bool hw_rx_read(uint8_t *byte);         /* FIFO'da sağlam bayt varsa true */
/* Açılıştan beri okunan sağlam ve hatalı (parite/çerçeve/taşma) bayt sayısı */
void hw_rx_counts(uint32_t *ok, uint32_t *err);
#endif
