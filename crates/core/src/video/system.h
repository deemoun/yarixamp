// Local input only. The host supplies a file descriptor on Linux or a wide file path on Windows.
#pragma once
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
typedef struct SystemReader SystemReader;
enum SystemCodec { SYS_AVC, SYS_HEVC, SYS_AAC };
SystemReader *sys_open(const void *local, enum SystemCodec codec, const char *container,
                       int ordinal, int width, int height, double *duration);
int sys_seek(SystemReader *reader, double time);
// Output is top-down BGRx or interleaved stereo float at 48 kHz. Returns bytes, zero at EOF.
int sys_next(SystemReader *reader, double *pts, uint8_t *dst, int capacity);
void sys_close(SystemReader *reader);
#ifdef __cplusplus
}
#endif
