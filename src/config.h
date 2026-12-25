#ifndef CONFIG_H
#define CONFIG_H

/* ---------- Pinler (Pico 2) ---------- */
#define PIN_SBUS 5   /* UART1 RX, giriş ters çevrilir */
#define PIN_SERVO 14 /* PWM7 A */
#define PIN_ESC 15   /* PWM7 B */
#define PIN_LED_CORNER {16, 17, 18, 19} /* ön sol, ön sağ, arka sol, arka sağ */

/* ---------- SBUS ---------- */
#define SBUS_GAP_US 2000 /* bu süreden uzun bayt boşluğu = yeni paket başlangıcı */

/* ---------- Kanal eşleme ---------- */
#define SBUS_RAW_MIN 172
#define SBUS_RAW_MAX 1811
#define US_MIN 1000
#define US_MAX 2000
#define US_NEUTRAL 1500

/* ---------- Kanallar (0 tabanlı: CH1 = 0) ---------- */
#define CH_STEER 0    /* CH1 direksiyon */
#define CH_THROTTLE 2 /* CH3 gaz */
#define CH_LIGHTS 4   /* CH5 farlar, 2 konum */
#define CH_TURN 5     /* CH6 sinyal, 3 konum */

/* ---------- Servo / ESC ayarları: {trim_us, min_us, max_us, reverse} ---------- */
#define STEER_CFG {0, 1000, 2000, false}
#define THROTTLE_CFG {0, 1000, 2000, false}
#define THROTTLE_FWD_PCT 100 /* ileri gaz limiti (%) */
#define THROTTLE_REV_PCT 100 /* fren/geri limiti (%) */

/* ---------- Güvenlik ---------- */
#define ARM_DEADBAND_US 50 /* nötr ±%5 */
#define FAILSAFE_MS 100
#define WATCHDOG_MS 100 /* ana döngü bu süre takılırsa yeniden başlat */
#define LINK_CONFIRM_FRAMES 3 /* bağlantı için art arda geçerli paket sayısı */

/* ---------- Anahtar eşikleri ---------- */
#define SWITCH_LOW_US 1250
#define SWITCH_HIGH_US 1750

/* ---------- Farlar (WS2812B) ---------- */
#define LED_BRIGHTNESS_PCT 40 /* global parlaklık; BEC akımını sınırlar */
#define BLINK_PERIOD_MS 667   /* 1,5 Hz sinyal; ilk yarı yanık */
#define LIGHTS_UPDATE_MS 20   /* ~50 Hz */
#define COLOR_WHITE {255, 255, 255}
#define COLOR_PARK  {60, 0, 0}
#define COLOR_BRAKE {255, 0, 0}
#define COLOR_AMBER {255, 100, 0}

/* Köşe sırası: ön sol, ön sağ, arka sol, arka sağ */
#define CORNER_MAX_LEDS 8
#define CORNER_LED_COUNT {1, 1, 1, 1}
/* Her köşedeki LED'lerin rolü: ROLE_LAMP (far/park/stop), ROLE_SIGNAL, ROLE_BOTH */
#define CORNER_ROLES { \
    {ROLE_BOTH}, /* ön sol */   \
    {ROLE_BOTH}, /* ön sağ */   \
    {ROLE_BOTH}, /* arka sol */ \
    {ROLE_BOTH}, /* arka sağ */ \
}

#endif
