#include "debug.h"
#include <stdio.h>

static const char *link_name(link_t l) {
    switch (l) {
    case LINK_OK: return "OK";
    case LINK_FAILSAFE: return "FAILSAFE";
    case LINK_NONE:
    default: return "NONE";
    }
}

int debug_format(char *buf, size_t n, const sbus_frame_t *f, const control_out_t *o, bool armed) {
    if (n == 0) {
        return 0;
    }
    buf[0] = '\0';
    size_t pos = 0;
    int total = 0;
    /* snprintf'i parça parça çağırır; tampon dolsa da toplam uzunluğu hesaplamaya devam eder. */
#define APPEND(...) do { \
        int w = snprintf(buf + pos, pos < n ? n - pos : 0, __VA_ARGS__); \
        if (w > 0) { total += w; pos = (size_t)total < n ? (size_t)total : n; } \
    } while (0)

    APPEND("link=%s arm=%d ch=", link_name(o->link), armed ? 1 : 0);
    for (int i = 0; i < SBUS_NUM_CH; i++) {
        APPEND(i ? ",%u" : "%u", (unsigned)f->ch[i]);
    }
    APPEND(" steer=%u thr=%u g1=%u g2=%u lights=%d turn=%c brake=%d\n",
           (unsigned)o->steer_us, (unsigned)o->throttle_us,
           (unsigned)o->gimbal_us[0], (unsigned)o->gimbal_us[1],
           o->headlights ? 1 : 0, o->turn < 0 ? 'L' : (o->turn > 0 ? 'R' : '-'),
           o->braking ? 1 : 0);
#undef APPEND
    buf[n - 1 < (size_t)total ? n - 1 : (size_t)total] = '\0';
    return total;
}
