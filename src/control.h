#ifndef CONTROL_H
#define CONTROL_H
#include <stdbool.h>
#include <stdint.h>
#include "sbus.h"

/* settings.h chan_cfg_t için control.h'yi içerir; döngü olmasın diye burada ileri bildirim (C11'de aynı typedef tekrarlanabilir). */
typedef struct settings settings_t;

typedef struct {
    int16_t trim_us;
    uint16_t min_us, max_us;
    bool reverse;
} chan_cfg_t;

typedef enum { LINK_NONE, LINK_OK, LINK_FAILSAFE } link_t;

typedef struct {
    uint16_t steer_us, throttle_us;
    link_t link;
    bool braking;
    bool headlights;
    int8_t turn; /* -1 sol, 0 kapalı, +1 sağ */
    uint16_t gimbal_us[2]; /* 0 = darbe yok (eksen kapalı) */
} control_out_t;

typedef struct {
    sbus_frame_t last;      /* son geçerli paket; failsafe biti gelirse last.failsafe = true */
    bool have_frame;        /* açılıştan beri bağlantı onaylandı mı */
    uint32_t last_valid_ms;
    uint8_t streak;         /* art arda geçerli paket sayısı (cfg->link_frames'te doyar) */
    bool armed;
} control_state_t;

uint16_t sbus_to_us(uint16_t raw);
uint16_t apply_channel(uint16_t us, const chan_cfg_t *cfg);
uint16_t apply_throttle_limit(uint16_t us, uint8_t fwd_pct, uint8_t rev_pct);
void control_init(control_state_t *s);
/* Bağlantıyı yeniden onaya düşürür (ör. flash yazımı SBUS'u durdurduktan sonra): link_frames geçerli
 * paket gelene kadar FAILSAFE, arm kapanır. */
void control_relink(control_state_t *s);
void control_on_frame(control_state_t *s, const sbus_frame_t *f, uint32_t now_ms, const settings_t *cfg);
/* config_mode true iken ESC nötrde tutulur ve arm kapanır; direksiyon, gimbal ve ışık girdileri canlı kalır.
 * Arm, hesaplanan gaz çıkışı (ESC'ye gidecek değer) 1500 ± arm_deadband içine girince açılır. */
control_out_t control_update(control_state_t *s, uint32_t now_ms, const settings_t *cfg, bool config_mode);

#endif
