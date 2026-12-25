#ifndef PARAMS_H
#define PARAMS_H
#include <stdbool.h>
#include <stdint.h>
#include "settings.h"

typedef enum { PT_BOOL, PT_U8, PT_I16, PT_U16, PT_RGB } param_type_t;

typedef struct {
    uint16_t id;
    param_type_t type;
    int32_t min, max, def;
    const char *name;
} param_desc_t;

/* Sayılar NACK kodlarıyla aynıdır. */
typedef enum {
    PARAM_OK = 0,
    PARAM_BAD_ID = 3,
    PARAM_OUT_OF_RANGE = 4,
    PARAM_INVALID_COMBO = 5,
} param_err_t;

uint16_t param_count(void);
/* index 0..param_count()-1; def settings_defaults'tan hesaplanır. */
bool param_desc(uint16_t index, param_desc_t *out);
bool param_get(const settings_t *s, uint16_t id, int32_t *out);
/* Tek parametrenin tip/sınır kontrolü + yazma. Parametreler arası kuralları (min < max, thr.min < 1500 < thr.max, switch.low < switch.high) denetlemez. */
param_err_t param_set_raw(settings_t *s, uint16_t id, int32_t value);
/* param_set_raw + settings_validate (kopya üzerinde); başarısızsa *s değişmez. */
param_err_t param_set(settings_t *s, uint16_t id, int32_t value);

#endif
