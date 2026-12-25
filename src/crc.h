#ifndef CRC_H
#define CRC_H
#include <stddef.h>
#include <stdint.h>

/* CRC16-CCITT-FALSE: poly 0x1021, init 0xFFFF, no reflection, xorout 0. */
uint16_t crc16_ccitt(const uint8_t *d, size_t n);

/* CRC32 IEEE: reflected poly 0xEDB88320, init and xorout 0xFFFFFFFF. */
uint32_t crc32_ieee(const uint8_t *d, size_t n);

#endif
