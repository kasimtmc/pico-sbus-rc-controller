#ifndef CHECK_H
#define CHECK_H
#include <stdio.h>

static int failures = 0;

#define CHECK(cond) do { if (!(cond)) { \
    printf("%s:%d: CHECK failed: %s\n", __FILE__, __LINE__, #cond); failures++; } } while (0)

#define CHECK_EQ(a, b) do { long _a = (long)(a), _b = (long)(b); if (_a != _b) { \
    printf("%s:%d: CHECK_EQ failed: %s == %ld, expected %ld\n", __FILE__, __LINE__, #a, _a, _b); \
    failures++; } } while (0)

#define RUN(test) do { test(); } while (0)
#define TEST_RESULT() (failures ? (printf("%d failure(s)\n", failures), 1) : 0)

#endif
