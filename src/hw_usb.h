#ifndef HW_USB_H
#define HW_USB_H
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

/* USB CDC, sadece protokol baytları (pico_stdio_usb üzerinden; reset arayüzü ve 1200 baud BOOTSEL korunur).
 * Hiçbir çağrı beklemez. */

/* En fazla max bayt okur; hazır bayt yoksa hemen döner. */
size_t hw_usb_read(uint8_t *buf, size_t max);
/* TinyUSB TX FIFO'sunda yer olduğu kadar yazar ve gönderir; yazılan bayt sayısını döndürür. */
size_t hw_usb_write(const uint8_t *buf, size_t n);
bool hw_usb_connected(void);

#endif
