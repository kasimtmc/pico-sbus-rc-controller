#ifndef DEBUG_H
#define DEBUG_H
#include <stdbool.h>
#include <stddef.h>
#include "control.h"
#include "sbus.h"

#define DEBUG_LINE_MAX 192

/* Seri port için tek satırlık durum metni yazar ("\n" ile biter). snprintf gibi
 * yazılmak istenen uzunluğu döndürür; buf her zaman '\0' ile sonlanır. */
int debug_format(char *buf, size_t n, const sbus_frame_t *f, const control_out_t *o, bool armed);

#endif
