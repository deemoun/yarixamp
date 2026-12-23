// YarixAmp compatibility implementation for the eight-byte FyrewurX v1 APE.
// shortcut: approximate the original particles until reference frames are available.
#include "effect.h"
#include "effect_info.h"
#include <cmath>
#include <cstring>

struct FireConfig : Effect_Config {
    uint64_t color = 0xff8040;
};
struct FireInfo : Effect_Info {
    static constexpr const char* group = "Render";
    static constexpr const char* name = "FyrewurX";
    static constexpr const char* help = "Beat-triggered fireworks (FunkyFX v1 compatibility)";
    static constexpr int32_t legacy_id = -1;
    static constexpr const char* legacy_ape_id = "FunkyFX FyrewurX v1";
    static constexpr uint32_t num_parameters = 1;
    static constexpr Parameter parameters[] = {P_COLOR(offsetof(FireConfig, color), "Color")};
    EFFECT_INFO_GETTERS;
};
constexpr Parameter FireInfo::parameters[];

class Fire : public Configurable_Effect<FireInfo, FireConfig> {
    struct Spark { float x, y, dx, dy; int life; };
    Spark sparks[96] = {};
    unsigned cursor = 0, seed = 0;
    int frames = 100;
    float random_unit() {
        seed = seed * 1664525u + 1013904223u;
        return float(seed >> 8) / 16777216.f;
    }
   public:
    explicit Fire(AVS_Instance* avs) : Configurable_Effect(avs) {}
    Fire* clone() override { return new Fire(*this); }
    void load_legacy(unsigned char* data, int len) override {
        if (len != 8) { enabled = false; return; }
        uint32_t values[2];
        memcpy(values, data, 8);
        enabled = values[0] != 0;
        config.color = values[1];
    }
    int save_legacy(unsigned char* data) override {
        uint32_t values[] = {uint32_t(enabled), uint32_t(config.color)};
        memcpy(data, values, 8);
        return 8;
    }
    int render(char[2][2][576], int beat, int* pixels, int*, int w, int h) override {
        if (!enabled || (beat & 0x80000000)) return 0;
        if (++frames > 48 || (beat && frames > 5)) {
            frames = 0;
            if (!seed) seed = uint32_t(config.color);
            float x = (.15f + .7f * random_unit()) * w;
            float y = (.15f + .45f * random_unit()) * h;
            for (int i = 0; i < 32; ++i) {
                float a = random_unit() * 6.283185f, v = (.002f + .013f * random_unit()) * h;
                sparks[cursor++ % 96] = {x, y, std::cos(a)*v, std::sin(a)*v, 32};
            }
        }
        for (auto& s : sparks) {
            if (s.life <= 0) continue;
            int color = 0;
            for (int c = 0; c < 24; c += 8)
                color |= int(((config.color >> c) & 255) * s.life / 32) << c;
            for (int i = 0; i < 8; ++i) {
                s.x += s.dx/8; s.y += s.dy/8;
                int x = int(s.x), y = int(s.y);
                if (x >= 0 && x < w && y >= 0 && y < h) pixels[y*w+x] |= color;
            }
            s.dy += .00045f*h;
            --s.life;
        }
        return 0;
    }
};
Effect_Info* create_FyrewurX_Info() { return new FireInfo(); }
Effect* create_FyrewurX(AVS_Instance* avs) { return new Fire(avs); }
