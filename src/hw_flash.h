#ifndef HW_FLASH_H
#define HW_FLASH_H
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

/* Ayar kaydı: flash'ın son iki 4 KB sektörü (PICO_FLASH_SIZE_BYTES - 8192 ve - 4096). */

/* İki sektörün XIP adresleri (salt okunur). */
void hw_flash_read_sectors(const uint8_t **sec0, const uint8_t **sec1);
/* Sektörü siler, buf'ı yazar (len 256'nın katı, en fazla 4096), XIP'ten okuyup karşılaştırır.
 * Watchdog bu sürede durdurulur ve WATCHDOG_MS ile yeniden başlatılır. Bloklar (onlarca ms). */
bool hw_flash_write_sector(uint8_t sector, const uint8_t *buf, size_t len);

#endif
