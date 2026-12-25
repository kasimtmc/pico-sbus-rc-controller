#ifndef COBS_H
#define COBS_H
#include <stddef.h>
#include <stdint.h>

/* COBS-encode in[0..n) into out. Does not append the 0x00 terminator.
 * out must hold at least n + n/254 + 1 bytes. Returns the encoded length. */
size_t cobs_encode(const uint8_t *in, size_t n, uint8_t *out);

#endif
