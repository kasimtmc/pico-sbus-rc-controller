#include "cobs.h"

size_t cobs_encode(const uint8_t *in, size_t n, uint8_t *out) {
    size_t code_pos = 0, w = 1;
    uint8_t code = 1;
    for (size_t i = 0; i < n; i++) {
        if (in[i] == 0) {
            out[code_pos] = code;
            code_pos = w++;
            code = 1;
        } else {
            out[w++] = in[i];
            if (++code == 0xFF) {
                out[code_pos] = code;
                code_pos = w++;
                code = 1;
            }
        }
    }
    out[code_pos] = code;
    return w;
}
