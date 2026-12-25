#ifndef HW_SBUS_H
#define HW_SBUS_H
#include <stdbool.h>
#include <stdint.h>
void hw_sbus_init(void);
bool hw_sbus_read(uint8_t *byte); /* FIFO'da sağlam bayt varsa true */
#endif
