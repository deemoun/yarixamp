#pragma once
#include <stdbool.h>

void yarixamp_video_tiles(unsigned, unsigned, bool, int, void *,
    void (*)(void *, unsigned, unsigned, unsigned, unsigned, unsigned, unsigned));
