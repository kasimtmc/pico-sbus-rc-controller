#include "hw_usb.h"
#include "pico/stdio.h"
#include "pico/stdio/driver.h"
#include "pico/stdio_usb.h"
#include "tusb.h"

/* Kilit kararı: TinyUSB'yi pico_stdio_usb'nin arka plan görevi (düşük öncelikli IRQ'da tud_task)
 * ile paylaşıyoruz. SDK bunu stdio_usb.c içindeki statik stdio_usb_mutex ile korur: IRQ tarafı
 * mutex_try_enter ile alır, alamazsa o turu atlar; ana kod tarafı (stdio_usb_out_chars,
 * stdio_usb_in_chars) mutex'i tutarken tud_cdc_* çağırır. Mutex statik olduğu için doğrudan
 * alınamaz; bu yüzden TinyUSB'ye hiç doğrudan yazmıyoruz, SDK'nın kendi sürücü fonksiyonları
 * üzerinden gidiyoruz (aynı kilit). Ana döngü bu mutex'i hiç beklemez: tek diğer sahip IRQ'dur ve
 * IRQ, kesilen ana kod devam etmeden mutex'i bırakır. */

size_t hw_usb_read(uint8_t *buf, size_t max) {
    size_t n = 0;
    while (n < max) {
        int c = stdio_getchar_timeout_us(0); /* stdio_usb_in_chars: kilit altında tud_cdc_read */
        if (c < 0) break;                    /* PICO_ERROR_TIMEOUT: hazır bayt yok */
        buf[n++] = (uint8_t)c;
    }
    return n;
}

size_t hw_usb_write(const uint8_t *buf, size_t n) {
    if (n == 0 || !stdio_usb_connected()) return 0;
    /* Kilitsiz durum okuması (SDK stdio_usb_in_chars'taki gibi): IRQ'daki tud_task yalnızca yer açar,
     * yer azaltan tek yazar biziz; yani okunan değer kadar yazmak her zaman sığar. */
    uint32_t avail = tud_cdc_write_available();
    if (n > avail) n = avail;
    if (n == 0) return 0;
    /* stdio_usb_out_chars: kilit altında tud_cdc_write + tud_task + tud_cdc_write_flush.
     * n <= avail olduğundan bekleme dalına (PICO_STDIO_USB_STDOUT_TIMEOUT_US) hiç girmez. */
    stdio_usb.out_chars((const char *)buf, (int)n);
    return n;
}

bool hw_usb_connected(void) { return stdio_usb_connected(); }
