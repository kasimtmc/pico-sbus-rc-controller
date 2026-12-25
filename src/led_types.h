#ifndef LED_TYPES_H
#define LED_TYPES_H
#include <stdint.h>

typedef struct { uint8_t r, g, b; } rgb_t;
typedef enum { CORNER_FL, CORNER_FR, CORNER_RL, CORNER_RR, CORNER_COUNT } corner_t;
typedef enum { ROLE_LAMP, ROLE_SIGNAL, ROLE_BOTH } led_role_t;

#endif
