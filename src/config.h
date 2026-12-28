#ifndef CONFIG_H
#define CONFIG_H

/* ---------- Pinler (Pico 2) ---------- */
#define PIN_SBUS 5   /* UART1 RX: SBUS (ters) ya da iBUS servo çıkışı */
#define PIN_IBUS_SENS 1 /* iBUS SENS portu, tek kablo (PIO1) */
#define PIN_BATT_ADC 26 /* ADC0: pil voltaj bölücüsü (en çok 3,3 V!) */
#define PIN_SERVO 14 /* PWM7 A */
#define PIN_ESC 15   /* PWM7 B */
#define PIN_GIMBAL1 12 /* PWM6 A */
#define PIN_GIMBAL2 13 /* PWM6 B */
#define PIN_FAN 10      /* PWM5 A, N-MOSFET gate (O4 soğutma fanı, PWM modu) */
#define PIN_FAN_SERVO 0 /* PWM0 A, servo kartlı fanın sinyali (servo modu) */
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
#define CH_GIMBAL1 6  /* CH7 gimbal eksen 1 */
#define CH_GIMBAL2 7  /* CH8 gimbal eksen 2 */
#define CH_NONE 16    /* kanal atanmamış (yalnız ch.arm için) */
#define SENSOR_UPDATE_MS 50 /* pil ve sıcaklık ölçüm aralığı */
#define RX_PROTOCOL 0      /* alıcı: 0 otomatik algıla, 1 SBUS, 2 iBUS */
#define BATT_RATIO_X100 500 /* 30k/7,5k modülü: 5,00 */
#define CH_ARM CH_NONE /* arm anahtarı: yoksa gaz nötr görülünce kendiliğinden arm olur */

/* ---------- Servo / ESC ayarları ----------
 * TRIM: µs kaydırma, MIN/MAX: uç noktalar (1000–2000 içinde), REVERSE: yön ters çevirme.
 * Sınır dışı değerler derlemeyi durdurur (control.c'deki _Static_assert'ler). */
#define STEER_TRIM_US 0
#define STEER_MIN_US 1000
#define STEER_MAX_US 2000
#define STEER_REVERSE false

#define THROTTLE_TRIM_US 0
#define THROTTLE_MIN_US 1000
#define THROTTLE_MAX_US 2000
#define THROTTLE_REVERSE false

/* Gimbal: kapalı eksen hiç darbe üretmez (servo serbest kalır). */
#define GIMBAL1_ENABLED true
#define GIMBAL1_TRIM_US 0
#define GIMBAL1_MIN_US 1000
#define GIMBAL1_MAX_US 2000
#define GIMBAL1_REVERSE false

#define GIMBAL2_ENABLED false /* şimdilik kullanılmıyor */
#define GIMBAL2_TRIM_US 0
#define GIMBAL2_MIN_US 1000
#define GIMBAL2_MAX_US 2000
#define GIMBAL2_REVERSE false

#define THROTTLE_FWD_PCT 100 /* ileri gaz limiti (%, en fazla 100) */
#define THROTTLE_REV_PCT 100 /* fren/geri limiti (%, en fazla 100) */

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

/* ---------- Fan (O4 Air Unit soğutması) ---------- */
#define FAN_DUTY_PCT 100 /* 0 = kapalı, 100 = tam hız; açılışta hemen başlar */
#define FAN_PWM_HZ 25000 /* duyulabilir aralığın üstü */
/* 0 = MOSFET'li fan (GP10, FAN_PWM_HZ PWM), 1 = servo kartlı fan (GP0, ör. SG90): 50 Hz darbe,
 * darbe genişliği FAN_SERVO_STOP_US / FAN_SERVO_SPAN_US ile. Seçili olmayan pin düşük kalır. */
#define FAN_MODE 0
#define FAN_REVERSE 0
/* Servo modunda darbe = başlangıç + %×aralık/100 (µs); %0'da darbe yok (servo durur).
 * Varsayılan, hardware/sogutucu'daki SG90 için Arduino'da ölçüldü: hız yalnız write(85)–write(100)
 * arasında değişiyor (arduino-pico: write 0..180 → 1000..2000 µs), yani 1472–1555 µs.
 * Başka servoda uygulamadan ayarlanır. */
#define FAN_SERVO_STOP_US 1471
#define FAN_SERVO_SPAN_US 84

#endif
