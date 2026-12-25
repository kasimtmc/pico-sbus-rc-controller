#include "hw_flash.h"
#include <string.h>
#include "config.h"
#include "hardware/flash.h"
#include "hardware/watchdog.h"
#include "pico/flash.h"
#include "store.h"

#define STORE_OFFSET (PICO_FLASH_SIZE_BYTES - 2 * STORE_SECTOR_SIZE)
#define FLASH_SAFE_TIMEOUT_MS 10 /* tek çekirdek: sadece IRQ kapatılır, bekleme yok */

_Static_assert(STORE_SECTOR_SIZE == FLASH_SECTOR_SIZE, "kayıt sektörü flash sektörüyle aynı olmalı");
_Static_assert(STORE_PAGE_SIZE == FLASH_PAGE_SIZE, "kayıt sayfası flash sayfasıyla aynı olmalı");

typedef struct {
    uint32_t offset;
    const uint8_t *buf;
    size_t len;
} write_job_t;

static const uint8_t *sector_ptr(uint8_t sector) {
    return (const uint8_t *)(XIP_BASE + STORE_OFFSET + (uint32_t)sector * STORE_SECTOR_SIZE);
}

void hw_flash_read_sectors(const uint8_t **sec0, const uint8_t **sec1) {
    *sec0 = sector_ptr(0);
    *sec1 = sector_ptr(1);
}

static void do_write(void *param) {
    const write_job_t *j = param;
    flash_range_erase(j->offset, STORE_SECTOR_SIZE);
    flash_range_program(j->offset, j->buf, j->len);
}

bool hw_flash_write_sector(uint8_t sector, const uint8_t *buf, size_t len) {
    if (sector > 1 || len == 0 || len > STORE_SECTOR_SIZE || len % STORE_PAGE_SIZE != 0) return false;
    write_job_t job = {STORE_OFFSET + (uint32_t)sector * STORE_SECTOR_SIZE, buf, len};
    watchdog_disable(); /* sektör silme WATCHDOG_MS'ten uzun sürebilir */
    int rc = flash_safe_execute(do_write, &job, FLASH_SAFE_TIMEOUT_MS);
    watchdog_enable(WATCHDOG_MS, true);
    if (rc != PICO_OK) return false;
    return memcmp(sector_ptr(sector), buf, len) == 0;
}
