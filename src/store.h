#ifndef STORE_H
#define STORE_H
#include <stddef.h>
#include <stdint.h>
#include "settings.h"

#define STORE_SECTOR_SIZE 4096
#define STORE_PAGE_SIZE 256

typedef enum { STORE_LOADED, STORE_DEFAULTS_EMPTY, STORE_DEFAULTS_INVALID } store_result_t;

/* En yeni geçerli kaydı yükler (seri aritmetikle sequence karşılaştırması).
 * Yeni kayıt bozuk ya da doğrulamadan geçmiyorsa diğer sektördeki geçerli kayda düşer.
 * Geçerli kayıt yoksa *out varsayılanlardır; hiçbir sektörde kayıt izi yoksa
 * STORE_DEFAULTS_EMPTY, bozuk iz varsa STORE_DEFAULTS_INVALID döner.
 * Yazma hedefi her zaman 1 - *active_sector, yeni sequence = *sequence + 1.
 * Kayıt yoksa active_sector = 1, sequence = 0 (hedef sektör 0, sequence 1). */
store_result_t store_load(const uint8_t *sec0, const uint8_t *sec1, settings_t *out,
                          uint8_t *active_sector, uint32_t *sequence);

/* Kaydı buf'a yazar, 256'nın katına 0xFF ile doldurur. cap yetmezse 0 döner. */
size_t store_serialize(const settings_t *s, uint32_t sequence, uint8_t *buf, size_t cap);

#endif
