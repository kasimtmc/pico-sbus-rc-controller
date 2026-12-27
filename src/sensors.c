#include "sensors.h"

uint16_t batt_mv(uint16_t raw, uint16_t ratio_x100) {
    uint64_t mv = ((uint64_t)raw * 3300u * ratio_x100 + 409500u / 2) / 409500u;
    return mv > UINT16_MAX ? UINT16_MAX : (uint16_t)mv;
}

int16_t temp_dc(uint16_t raw) {
    int32_t uv = (int32_t)((uint32_t)raw * 3300000u / 4095u);
    return (int16_t)(270 - (uv - 706000) * 10 / 1721);
}

void batt_filter_init(batt_filter_t *f) {
    f->acc = 0;
    f->primed = false;
}

uint16_t batt_filter_add(batt_filter_t *f, uint16_t mv) {
    int32_t x = (int32_t)mv << 4;
    if (!f->primed) {
        f->acc = x;
        f->primed = true;
    } else {
        f->acc += (x - f->acc) / 8;
    }
    return (uint16_t)((f->acc + 8) >> 4);
}
