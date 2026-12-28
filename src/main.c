#include "pico/stdlib.h"
#include "pico/bootrom.h"
#if PICO_RP2350
#include "boot/picoboot_constants.h"
#endif
#include "hardware/watchdog.h"
#include "config.h"
#include "control.h"
#include "frame.h"
#include "hw_flash.h"
#include "hw_pwm.h"
#include "hw_adc.h"
#include "hw_ibus_sens.h"
#include "hw_rx.h"
#include "hw_usb.h"
#include "hw_ws2812.h"
#include "lights.h"
#include "proto.h"
#include "ibus.h"
#include "rxsel.h"
#include "sbus.h"
#include "sensors.h"
#include "settings.h"
#include "store.h"

#define USB_READ_MAX 256      /* döngü turu başına en fazla okunan bayt */
#define USB_TX_CHUNK 256      /* kuyruktan bir seferde alınan bayt */
#define REBOOT_DRAIN_US 50000 /* REBOOT/BOOTSEL öncesi kuyruğu boşaltma süresi sınırı */

static settings_t cfg;
static proto_t proto;
static frame_rx_t usb_rx;
static frame_t rx_frame;
/* USB'den okunmuş ama henüz frame_rx'e verilmemiş baytlar: SAVE'den sonra tur kesilince kalanı sonraki turda işlenir. */
static uint8_t usb_in[USB_READ_MAX];
static size_t usb_in_len, usb_in_off;
static uint8_t save_buf[STORE_SECTOR_SIZE];
static uint8_t store_active; /* store_load'un bulduğu sektör; yazma hedefi 1 - store_active */
static uint32_t store_seq;

/* Kuyruktan alınmış ama USB'ye henüz tamamı yazılamamış baytlar: kısmi yazmada veri kaybolmaz. */
static struct {
    uint8_t buf[USB_TX_CHUNK];
    size_t len, off;
} usb_tx;

static uint32_t now_ms(void) { return to_ms_since_boot(get_absolute_time()); }

static void update_lights(const control_out_t *o, uint32_t now) {
    rgb_t px[CORNER_MAX_LEDS];
    for (int c = 0; c < CORNER_COUNT; c++) {
        uint8_t n = cfg.led_count[c];
        for (uint8_t i = 0; i < CORNER_MAX_LEDS; i++) {
            /* Sayı azaltılınca artık kullanılmayan LED'ler sönsün diye kalanlara siyah gönderilir. */
            px[i] = i < n ? rgb_scale(lights_pixel((corner_t)c, cfg.led_role[c][i], o, now, &cfg), cfg.led_brightness)
                          : (rgb_t){0, 0, 0};
        }
        hw_ws2812_show((corner_t)c, px, CORNER_MAX_LEDS);
    }
}

/* Bir tur USB'ye yazar; hiç beklemez. */
static void usb_tx_pump(void) {
    if (usb_tx.off == usb_tx.len) {
        usb_tx.len = proto_txq_pop(&proto.tx, usb_tx.buf, sizeof usb_tx.buf);
        usb_tx.off = 0;
    }
    if (usb_tx.off < usb_tx.len) {
        usb_tx.off += hw_usb_write(usb_tx.buf + usb_tx.off, usb_tx.len - usb_tx.off);
    }
}

/* Bağlantı kesilince eski yanıtlar bir sonraki bağlantıya gitmesin, yarım çerçeve kalmasın. */
static void usb_reset_session(void) {
    usb_tx.len = usb_tx.off = 0;
    while (proto_txq_pop(&proto.tx, usb_tx.buf, sizeof usb_tx.buf)) {
    }
    usb_in_len = usb_in_off = 0;
    frame_rx_init(&usb_rx);
}

/* Çıkışlar nötrlenir (ESC 1500, direksiyon son değer), kayıt diğer sektöre sequence + 1 ile yazılır. */
static bool save_settings(uint16_t steer_us) {
    hw_pwm_write(steer_us, US_NEUTRAL);
    uint8_t target = (uint8_t)(1u - store_active);
    size_t len = store_serialize(&cfg, store_seq + 1, save_buf, sizeof save_buf);
    bool ok = len != 0 && hw_flash_write_sector(target, save_buf, len);
    if (ok) {
        store_active = target;
        store_seq++;
    }
    return ok;
}

/* REBOOT/BOOTSEL: ACK gitsin diye kuyruğu en fazla 50 ms boşaltır, sonra yeniden başlar.
 * Kuyruk boşalsa da süre sonuna kadar beklenir: son baytlar TinyUSB'nin uç nokta tamponundan
 * bilgisayara geçene kadar (FIFO'nun boşalması bunu göstermez). */
static void __attribute__((noreturn)) reboot(proto_action_t act) {
    uint32_t start = time_us_32();
    while (hw_usb_connected() && (uint32_t)(time_us_32() - start) < REBOOT_DRAIN_US) {
        watchdog_update();
        usb_tx_pump();
    }
    if (act == PROTO_ACT_BOOTSEL) {
        rom_reset_usb_boot(0, 0);
    }
#if PICO_RP2350
    /* Donanim testinde watchdog_reboot bir kez BOOTSEL'de kaldi; ROM cagrisi acilis turunu
     * acikca normal yapar. Hata donerse (basarida donmez) watchdog'a dusulur. */
    rom_reboot(REBOOT2_FLAG_REBOOT_TYPE_NORMAL | REBOOT2_FLAG_NO_RETURN_ON_SUCCESS, 10, 0, 0);
#endif
    watchdog_reboot(0, 0, 0);
    for (;;) {
        tight_loop_contents();
    }
}

/* Pil (açıksa) ve kart sıcaklığı; iBUS sensör hattına da verilir. Pil kapalıyken sensör
 * listesinde yalnız sıcaklık olur (alıcı listeyi açılışta öğrenir). */
static void update_sensors(batt_filter_t *f, uint16_t *batt, int16_t *temp) {
    *temp = temp_dc(hw_adc_temp_raw());
    ibus_sensor_t s[IBUS_SENS_MAX];
    uint8_t n = 0;
    if (cfg.batt_enabled) {
        *batt = batt_filter_add(f, batt_mv(hw_adc_batt_raw(), cfg.batt_ratio_x100));
        s[n++] = (ibus_sensor_t){IBUS_SENS_EXTV, ibus_extv_value(*batt)};
    } else {
        *batt = 0;
        batt_filter_init(f);
    }
    s[n++] = (ibus_sensor_t){IBUS_SENS_TEMP, ibus_temp_value(*temp)};
    hw_ibus_sens_set(s, n);
}

int main(void) {
    hw_pwm_init(); /* önce: servo/ESC hemen nötr görür */
    hw_fan_init(); /* fan pinleri düşük; değer ayar yüklenince */
    stdio_init_all(); /* USB CDC + reset arayüzü (1200 baud BOOTSEL) */

    settings_defaults(&cfg);
    const uint8_t *sec0, *sec1;
    hw_flash_read_sectors(&sec0, &sec1);
    bool defaults_loaded = store_load(sec0, sec1, &cfg, &store_active, &store_seq) != STORE_LOADED;
    /* Fan değeri ayar yüklendikten sonra verilir: servo kartı yanlış darbe görmez. */
    uint8_t fan_duty = cfg.fan_duty, fan_mode = cfg.fan_mode;
    bool fan_rev = cfg.fan_reverse;
    uint16_t fan_stop = cfg.fan_stop_us, fan_span = cfg.fan_span_us;
    hw_fan_set(fan_mode, fan_duty, fan_rev, fan_stop, fan_span);

    rx_select_t rxs;
    rx_select_init(&rxs, cfg.rx_protocol, now_ms());
    hw_rx_init(rxs.proto);
    hw_adc_init();
    hw_ibus_sens_init();
    hw_ws2812_init();
#ifdef PICO_DEFAULT_LED_PIN
    gpio_init(PICO_DEFAULT_LED_PIN);
    gpio_set_dir(PICO_DEFAULT_LED_PIN, GPIO_OUT);
#endif

    /* Sadece watchdog_enable sonrası gerçek zaman aşımı: watchdog_caused_reboot REBOOT komutunda
     * (watchdog_reboot) ve UF2 yüklemesinde de true döner, beklenmeyen sıfırlamaları gizlerdi. */
    proto_init(&proto, &cfg, FW_VERSION, RC_BOARD_NAME, watchdog_enable_caused_reboot() ? 1 : 0, defaults_loaded);
    frame_rx_init(&usb_rx);

    sbus_parser_t parser;
    sbus_parser_init(&parser);
    ibus_parser_t iparser;
    ibus_parser_init(&iparser);
    batt_filter_t batt_f;
    batt_filter_init(&batt_f);
    uint16_t batt = 0;
    int16_t temp = 0;
    uint32_t next_sensor_ms = 0;
    control_state_t ctl;
    control_init(&ctl);
    control_out_t out = control_update(&ctl, now_ms(), &cfg, false); /* bağlantı yok: nötr çıkış */
    uint32_t next_lights_ms = 0;
    uint16_t loop_max_us = 0;
    uint32_t sbus_frames = 0;
    bool was_connected = false;

    /* Döngü takılırsa (hard fault, kilitlenme) kart sıfırlanır: PWM durur, ESC kendi failsafe'ine geçer. */
    watchdog_enable(WATCHDOG_MS, true);

    for (;;) {
        uint32_t loop_start = time_us_32();
        bool flash_written = false;
        watchdog_update();

        uint8_t byte;
        sbus_frame_t frame;
        bool got_frame = false;
        while (hw_rx_read(&byte)) {
            bool ok = rxs.proto == RX_PROTO_IBUS ? ibus_parser_feed(&iparser, byte, &frame)
                                                 : sbus_parser_feed(&parser, byte, time_us_32(), &frame);
            if (ok) {
                got_frame = true;
                sbus_frames++;
                control_on_frame(&ctl, &frame, now_ms(), &cfg);
            }
        }
        if (rx_select_update(&rxs, cfg.rx_protocol, now_ms(), got_frame)) {
            hw_rx_set_proto(rxs.proto);
            sbus_parser_init(&parser);
            ibus_parser_init(&iparser);
        }

        bool connected = hw_usb_connected();
        if (was_connected && !connected) {
            usb_reset_session();
        }
        was_connected = connected;

        /* Önceki turdan bayt kalmadıysa yenisini oku. Bir turda en fazla bir flash yazımı: SAVE
         * işlenince kalan baytlar usb_in'de bekler, sonraki turda (SBUS ve PWM döndükten sonra) işlenir. */
        if (usb_in_off == usb_in_len) {
            usb_in_len = hw_usb_read(usb_in, sizeof usb_in);
            usb_in_off = 0;
        }
        while (usb_in_off < usb_in_len) {
            if (!frame_rx_feed(&usb_rx, usb_in[usb_in_off++], &rx_frame)) continue;
            /* Eylemler eşzamanlı: proto tek bir bekleyen seq tutar, sonraki çerçeveden önce bitmeli. */
            proto_action_t act = proto_handle(&proto, &rx_frame, now_ms(), ctl.armed, out.throttle_us);
            if (act == PROTO_ACT_SAVE) {
                proto_action_done(&proto, save_settings(out.steer_us));
                /* Yazım sırasında SBUS okunmadı: bağlantı yeniden onaylanmalı (tasarım belgesi). */
                control_relink(&ctl);
                flash_written = true;
                break;
            } else if (act == PROTO_ACT_REBOOT || act == PROTO_ACT_BOOTSEL) {
                reboot(act);
            }
        }

        uint32_t now = now_ms();
        out = control_update(&ctl, now, &cfg, proto.config_mode);
        hw_pwm_write(out.steer_us, out.throttle_us);
        hw_pwm_write_gimbal(out.gimbal_us[0], out.gimbal_us[1]);

        if (cfg.fan_duty != fan_duty || cfg.fan_mode != fan_mode || cfg.fan_reverse != fan_rev
            || cfg.fan_stop_us != fan_stop || cfg.fan_span_us != fan_span) {
            fan_duty = cfg.fan_duty;
            fan_mode = cfg.fan_mode;
            fan_rev = cfg.fan_reverse;
            fan_stop = cfg.fan_stop_us;
            fan_span = cfg.fan_span_us;
            hw_fan_set(fan_mode, fan_duty, fan_rev, fan_stop, fan_span);
        }

#ifdef PICO_DEFAULT_LED_PIN
        gpio_put(PICO_DEFAULT_LED_PIN, status_led(out.link, now));
#endif
        if ((int32_t)(now - next_lights_ms) >= 0) {
            next_lights_ms = now + LIGHTS_UPDATE_MS;
            update_lights(&out, now);
        }

        if ((int32_t)(now - next_sensor_ms) >= 0) {
            next_sensor_ms = now + SENSOR_UPDATE_MS;
            update_sensors(&batt_f, &batt, &temp);
        }

        uint32_t sbus_ok, sbus_err;
        hw_rx_counts(&sbus_ok, &sbus_err);
        proto_status_in_t st = {
            .frame = &ctl.last,
            .out = &out,
            .armed = ctl.armed,
            .loop_max_us = loop_max_us,
            .rx_crc_errors = frame_rx_errors(&usb_rx),
            .sbus_bytes = sbus_ok,
            .sbus_errors = sbus_err,
            .sbus_frames = sbus_frames,
            .rx_status = rx_select_status(&rxs, now),
            .batt_mv = batt,
            .temp_dc = temp,
        };
        proto_tick(&proto, now, connected, &st);
        usb_tx_pump();

        /* Flash yazılan tur (onlarca ms) ölçüme katılmaz; o tur zaten ayar modunda ve nötrdedir. */
        if (!flash_written) {
            uint32_t dt = time_us_32() - loop_start;
            if (dt > loop_max_us) loop_max_us = dt > UINT16_MAX ? UINT16_MAX : (uint16_t)dt;
        }
    }
}
