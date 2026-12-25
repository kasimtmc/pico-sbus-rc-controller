#ifndef CONFIG_H
#define CONFIG_H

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

/* ---------- Anahtar eşikleri ---------- */
#define SWITCH_LOW_US 1250
#define SWITCH_HIGH_US 1750

#endif
