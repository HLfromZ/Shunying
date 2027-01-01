#pragma once
#include <time.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C"
#endif
bool sy_local_time(uint16_t *out) {
    time_t now = time(NULL);
    struct tm stamp;
#ifdef _WIN32
    if (localtime_s(&stamp, &now) != 0) return false;
#else
    if (!localtime_r(&now, &stamp)) return false;
#endif
    out[0] = stamp.tm_year + 1900;
    out[1] = stamp.tm_mon + 1;
    out[2] = stamp.tm_mday;
    out[3] = stamp.tm_hour;
    out[4] = stamp.tm_min;
    out[5] = stamp.tm_sec;
    return true;
}
