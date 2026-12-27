#ifndef RXSEL_H
#define RXSEL_H
/* Alıcı protokolü seçimi. Otomatikte SBUS ve iBUS sırayla RX_SCAN_MS dinlenir; sağlam paket
 * gelince o protokolde kalınır, RX_UNLOCK_MS boyunca hiç paket gelmezse yeniden aranır. Arama
 * sırasında zaten paket yoktur: denetim failsafe'tedir (ESC nötr, kilit kapalı). */
#include <stdbool.h>
#include <stdint.h>

#define RX_SCAN_MS 500
#define RX_UNLOCK_MS 2000
#define RX_SIGNAL_MS 200 /* durumda "alınıyor" sayılmak için son paketin en eski yaşı */

enum { RX_MODE_AUTO = 0, RX_MODE_SBUS = 1, RX_MODE_IBUS = 2 }; /* rx.protocol ayarı */
typedef enum { RX_PROTO_SBUS = 1, RX_PROTO_IBUS = 2 } rx_proto_t;
enum { RX_STATUS_SEARCHING = 0 }; /* durum mesajı: 0 aranıyor/sinyal yok, 1 SBUS, 2 iBUS */

typedef struct {
    uint8_t mode;
    rx_proto_t proto;
    bool locked;
    bool have_frame;
    uint32_t since_ms;      /* bu protokolün dinlenmeye başladığı an */
    uint32_t last_frame_ms;
} rx_select_t;

void rx_select_init(rx_select_t *s, uint8_t mode, uint32_t now_ms);
/* Her turda çağrılır; protokol değiştiyse true (UART yeniden kurulmalı). */
bool rx_select_update(rx_select_t *s, uint8_t mode, uint32_t now_ms, bool got_frame);
uint8_t rx_select_status(const rx_select_t *s, uint32_t now_ms);

#endif
