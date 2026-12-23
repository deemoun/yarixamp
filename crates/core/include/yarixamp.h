#pragma once
#include <stddef.h>
#include <stdint.h>
#include <stdbool.h>

// Calls are synchronous. The caller owns the input for the duration of the call.
// Release each returned buffer once with yarixamp_free. NULL indicates failure.
typedef struct { uint8_t *data; size_t len; } YarixAmpBuffer;
void yarixamp_free(YarixAmpBuffer buffer);
YarixAmpBuffer yarixamp_hls(const char *base, const uint8_t *data, size_t len, int64_t next);
YarixAmpBuffer yarixamp_hls_audio(const uint8_t *data, size_t len, bool *aac);
YarixAmpBuffer yarixamp_stations(const char *provider, const char *source, const uint8_t *data, size_t len, size_t limit);
YarixAmpBuffer yarixamp_eq_builtins(void);
// Empty input reads the library. One JSON preset updates it and returns the full list.
YarixAmpBuffer yarixamp_eq_users(const char *path, const uint8_t *data, size_t len);
// Input is the saved preset list. NULL means no matching genre.
YarixAmpBuffer yarixamp_eq_genre(const char *genre, const uint8_t *data, size_t len);
YarixAmpBuffer yarixamp_plugin_capabilities(void);
YarixAmpBuffer yarixamp_plugin_general(const uint8_t *data, size_t len);
YarixAmpBuffer yarixamp_eq_load(const uint8_t *data, size_t len);
YarixAmpBuffer yarixamp_eq_save(const uint8_t *data, size_t len);
#define YARIXAMP_M3U 1U
#define YARIXAMP_PLS 2U
#define YARIXAMP_XSPF 3U
#define YARIXAMP_CUE 4U
YarixAmpBuffer yarixamp_playlist(const uint8_t *data, size_t len, uint32_t kind);
YarixAmpBuffer yarixamp_export(const uint8_t *data, size_t len, uint32_t kind, bool extended);
// Return UTF-8. Repair expects a UTF-8 string, otherwise decode raw bytes.
YarixAmpBuffer yarixamp_text(const uint8_t *data, size_t len, bool repair);
YarixAmpBuffer yarixamp_icy_title(const uint8_t *data, size_t len);
// 0 reconcile, 1 copy to v1, 2 copy to v2, 3 list genres.
YarixAmpBuffer yarixamp_id3_draft(uint8_t action, const uint8_t *data, size_t len);
YarixAmpBuffer yarixamp_id3v1_file(int fd);
double yarixamp_cue_seconds(const uint8_t *data, size_t len);
// -1 means no current track or no next track.
// Shuffle the caller's writable array in place.
void yarixamp_shuffle(size_t *order, size_t count, double rate, uint64_t seed);
#define YARIXAMP_REMOVE 1U
#define YARIXAMP_CROP 2U
#define YARIXAMP_MOVE 3U
#define YARIXAMP_UP 4U
#define YARIXAMP_DOWN 5U
// selected and order each hold count elements and must not overlap. Returns output count or -1.
intptr_t yarixamp_edit(const uint8_t *selected, size_t count, uint32_t action, size_t destination, size_t *order);
#if defined(__unix__) || defined(__APPLE__)
// Borrow a fresh readable file descriptor and advance its offset.
YarixAmpBuffer yarixamp_vorbis_file(int fd);
#endif
YarixAmpBuffer yarixamp_vorbis_entries(const uint8_t *data, size_t len);
typedef struct { size_t position; size_t current; } YarixAmpInsertion;
// Requires at least one new row. A negative current index indicates no playing row.
YarixAmpInsertion yarixamp_insertion(size_t count, intptr_t current, size_t requested, size_t added);
// The synchronous comparator returns a negative, zero or positive value for original row indices.
typedef int32_t (*YarixAmpCompare)(const void *, size_t, size_t);
bool yarixamp_sort(size_t *order, size_t count, const void *context, YarixAmpCompare compare);
YarixAmpBuffer yarixamp_bookmarks(const uint8_t *data, size_t len);
YarixAmpBuffer yarixamp_unique(const uint8_t *data, size_t len);
#if defined(__unix__) || defined(__APPLE__)
// Pass NULL for a lightweight read. Free both returned buffers after a full read.
YarixAmpBuffer yarixamp_metadata(int fd, YarixAmpBuffer *cover);
YarixAmpBuffer yarixamp_folder_art(const char *path);
YarixAmpBuffer yarixamp_save_mp3(const char *path, const uint8_t *json, size_t len, const uint8_t *art, size_t size);
int64_t yarixamp_silent_edges(const char *path, double db, double seconds, int64_t *trail);
bool yarixamp_render_midi(int input_fd, int output_fd);
YarixAmpBuffer yarixamp_id3v2_file(int fd);
#endif

// The receiver owns each buffer. Names and context are borrowed only during the call.
// Image data is premultiplied sRGB RGBA. A zero width denotes an encoded CUR or ANI file.
typedef void (*YarixAmpAsset)(void *, const uint8_t *, size_t, size_t, size_t, YarixAmpBuffer);
YarixAmpBuffer yarixamp_skin(const char *path, void *context, YarixAmpAsset receive);
YarixAmpBuffer yarixamp_skin_readme(const char *path);
YarixAmpBuffer yarixamp_regions(const uint8_t *data, size_t len);
YarixAmpBuffer yarixamp_sprites(void);
YarixAmpBuffer yarixamp_font(void);
// Three 5x6 RGBA cells (space, H, E) in, six RGB scanline colors out. True for 5px fonts.
bool yarixamp_font_profile(const uint8_t cells[360], uint32_t colors[6]);

// SQLite handles serialize requests internally. Close once after the last call.
typedef struct YarixAmpLibrary YarixAmpLibrary;
YarixAmpBuffer yarixamp_library_views(void);
YarixAmpBuffer yarixamp_library_migrations(void);
YarixAmpLibrary *yarixamp_library_open(const char *path, const char *migrations, int32_t *version, bool *read_only);
void yarixamp_library_close(YarixAmpLibrary *library);
YarixAmpBuffer yarixamp_library_call(YarixAmpLibrary *library, const char *operation, const uint8_t *data, size_t len);

// Scan callbacks are synchronous. Each batch belongs to the receiver. Return false to stop.
typedef struct YarixAmpIndex YarixAmpIndex;
YarixAmpIndex *yarixamp_index_new(void);
void yarixamp_index_free(YarixAmpIndex *index);
size_t yarixamp_index_upsert(const YarixAmpIndex *index, const char *path, double modified, size_t append);
size_t yarixamp_scan_batch(void);
typedef bool (*YarixAmpBatch)(const void *, YarixAmpBuffer);
bool yarixamp_scan(const YarixAmpIndex *index, const char *root, const char *extensions, const void *context,
                   bool (*cancelled)(void), YarixAmpBatch receive);
bool yarixamp_missing_file(const char *path);

// Compiled queries borrow row strings only during each match.
typedef struct YarixAmpQuery YarixAmpQuery;
YarixAmpQuery *yarixamp_query(const char *text, bool search, YarixAmpBuffer *error);
void yarixamp_query_free(YarixAmpQuery *query);
bool yarixamp_matches(const YarixAmpQuery *query, const char *filename, const char *artist,
                      const char *title, const char *album, const char *genre, const char *year,
                      const char *comment, double length, int64_t track, bool video);

typedef struct YarixAmpDeck YarixAmpDeck;
#if defined(__unix__) || defined(__APPLE__)
// Borrow a fresh seekable descriptor. Read from one worker, close after the last read.
YarixAmpDeck *yarixamp_deck_open(int fd, uint64_t start, uint64_t frames, uint32_t rate, uint32_t channels);
#endif
uint32_t yarixamp_deck_read(YarixAmpDeck *deck, float *left, float *right, uint32_t count);
void yarixamp_deck_close(YarixAmpDeck *deck);

typedef struct YarixAmpControls YarixAmpControls;
typedef struct YarixAmpProcessor YarixAmpProcessor;
YarixAmpControls *yarixamp_controls_new(void);
void yarixamp_controls_free(YarixAmpControls *controls);
void yarixamp_control(const YarixAmpControls *controls, uint32_t index, float value);
YarixAmpProcessor *yarixamp_processor_new(uint32_t rate, uint32_t channels);
void yarixamp_processor_free(YarixAmpProcessor *processor);
// The render thread owns the processor and each output plane exclusively.
void yarixamp_process(YarixAmpProcessor *processor, const YarixAmpControls *controls, float **planes, uint32_t channels, uint32_t frames, bool reset);

typedef struct YarixAmpAnalyzer YarixAmpAnalyzer;
typedef struct YarixAmpVis YarixAmpVis;
YarixAmpVis *yarixamp_vis_new(void);
void yarixamp_vis_free(YarixAmpVis *);
void yarixamp_vis_append(YarixAmpVis *, const float *, size_t frames);
bool yarixamp_vis_analyze(YarixAmpVis *, char bytes[2304]);
void yarixamp_vis_blend(const uint32_t *,const uint32_t *,uint32_t *,size_t count,uint32_t mix);
typedef struct YarixAmpFrame YarixAmpFrame;
YarixAmpFrame *yarixamp_frame_new(void);
void yarixamp_frame_free(YarixAmpFrame *);
void yarixamp_frame_copy(YarixAmpFrame *,const float *,size_t frames);
typedef const uint32_t *(*YarixAmpGoomRender)(const float *,uint32_t,int32_t,float,const char *,const char *);
const uint32_t *yarixamp_frame_goom(const YarixAmpFrame *,YarixAmpGoomRender,int32_t effect);
typedef void (*YarixAmpMilkInput)(void *,const float *,uint32_t,int32_t);
void yarixamp_frame_milk(YarixAmpFrame *,void *,YarixAmpMilkInput,uint32_t max,void (*draw)(void *));
YarixAmpAnalyzer *yarixamp_fft_new(size_t n);
void yarixamp_fft_free(YarixAmpAnalyzer *);
bool yarixamp_fft(YarixAmpAnalyzer *, const void *planes, size_t channels, size_t start, size_t frames, float gain, float *bars, size_t b, float *wave, size_t w, size_t step);
#ifdef __APPLE__
uint32_t yarixamp_default_output(void);
uint32_t yarixamp_devices(uint32_t *ids, uint32_t capacity);
int32_t yarixamp_route(void *unit, uint32_t requested, bool force, bool *changed);
#endif
float yarixamp_track_gain(double db, double limit);
bool yarixamp_crossfade_due(double end, double time, double duration);
typedef struct { float incoming, outgoing; } YarixAmpLevels;
YarixAmpLevels yarixamp_crossfade(double progress, float incoming, float outgoing);
float yarixamp_fade(double progress, float start, float target);
// Input has n frames at the given stride. Output contains n / 2 dB bins.
void yarixamp_bins(YarixAmpAnalyzer *, const float *input, size_t stride, float *db);

typedef struct YarixAmpMix YarixAmpMix;
typedef struct YarixAmpRenderMix YarixAmpRenderMix;
YarixAmpMix *yarixamp_mix_new(void);
void yarixamp_mix_free(YarixAmpMix *);
YarixAmpRenderMix *yarixamp_render_new(const YarixAmpMix *);
void yarixamp_render_free(YarixAmpRenderMix *);
void yarixamp_master(const YarixAmpMix *, float level);
float yarixamp_fade_level(const YarixAmpMix *);
double yarixamp_remaining(const YarixAmpMix *, bool cross);
void yarixamp_transition(const YarixAmpMix *, bool cross, float target, double seconds);
void yarixamp_sum(const YarixAmpMix *, YarixAmpRenderMix *, float **first, float **second, float **radio, size_t channels, size_t frames, double rate);
float yarixamp_volume(const YarixAmpMix *);
void yarixamp_scale(float gain, float *plane, size_t frames);
#ifdef __APPLE__
void *yarixamp_output_open(uint32_t device, const void *format, uint32_t format_size, const void *render, void *context);
int32_t yarixamp_output_run(void *unit, bool start);
void yarixamp_output_close(void *unit);
#endif

typedef struct YarixAmpSRC YarixAmpSRC;
YarixAmpSRC *yarixamp_src_new(uint32_t input, uint32_t output, uint32_t channels);
uint32_t yarixamp_src_count(const YarixAmpSRC *, uint32_t frames, bool last);
bool yarixamp_src_process(YarixAmpSRC *, const float *l, const float *r, uint32_t n, float *left, float *right, uint32_t out, bool last);
void yarixamp_src_free(YarixAmpSRC *);
typedef struct YarixAmpStream YarixAmpStream;
YarixAmpStream *yarixamp_stream_new(bool aac, uint32_t rate, uint32_t channels);
YarixAmpStream *yarixamp_vorbis_stream(const uint8_t *data, size_t length, uint32_t rate, uint32_t channels);
int32_t yarixamp_stream_packet(YarixAmpStream *, const uint8_t *data, size_t length, float *left, float *right, uint32_t capacity);
void yarixamp_stream_free(YarixAmpStream *);

typedef struct YarixAmpRadioQueue YarixAmpRadioQueue;
YarixAmpRadioQueue *yarixamp_radio_new(uint32_t rate);
void yarixamp_radio_free(YarixAmpRadioQueue *);
void yarixamp_radio_prepare(const YarixAmpRadioQueue *);
double yarixamp_radio_buffered(const YarixAmpRadioQueue *);
bool yarixamp_radio_start(const YarixAmpRadioQueue *);
void yarixamp_radio_reset(const YarixAmpRadioQueue *);
bool yarixamp_radio_write(const YarixAmpRadioQueue *, const float *, const float *, uint32_t);
bool yarixamp_radio_read(const YarixAmpRadioQueue *, float *, float *, uint32_t);

typedef struct YarixAmpGraph YarixAmpGraph;
typedef void (*YarixAmpPluginProcess)(void *, void *, uint32_t);
YarixAmpGraph *yarixamp_graph_new(const YarixAmpMix *, double rate);
void yarixamp_graph_free(YarixAmpGraph *);
// Borrowed until mix_free. Single control thread. Transport calls report state changes.
typedef struct YarixAmpPlayer YarixAmpPlayer;
const YarixAmpPlayer *yarixamp_player(const YarixAmpMix *);
// Control thread only. Match asynchronous callbacks to the captured token.
size_t yarixamp_begin_load(const YarixAmpPlayer *);
size_t yarixamp_load_token(const YarixAmpPlayer *);
bool yarixamp_commit_load(const YarixAmpPlayer *, size_t, double, bool live, bool gapless);
size_t yarixamp_generation(const YarixAmpPlayer *);
size_t yarixamp_reschedule(const YarixAmpPlayer *);
double yarixamp_duration(const YarixAmpPlayer *);
double yarixamp_position(const YarixAmpPlayer *);
bool yarixamp_progress(const YarixAmpPlayer *, size_t, double);
bool yarixamp_finished(const YarixAmpPlayer *, size_t, double overlap);
typedef struct { uint32_t action; double seconds; } YarixAmpTransition;
enum { YARIXAMP_GAPLESS = 1, YARIXAMP_FADE_OUT = 2, YARIXAMP_CROSSFADE = 3 };
double yarixamp_start_fade(double start, double first, double minimum);
YarixAmpTransition yarixamp_schedule(const YarixAmpPlayer *, size_t generation, double end, double fade, double overlap, double lead);
typedef struct YarixAmpQueue YarixAmpQueue;
YarixAmpQueue *yarixamp_queue_new(void);
void yarixamp_queue_free(YarixAmpQueue *);
void yarixamp_queue_sync(YarixAmpQueue *, const void *uuids, size_t count, intptr_t current, bool shuffled, bool reset, uint64_t seed);
void yarixamp_queue_select(YarixAmpQueue *, intptr_t current, const void *uuid);
intptr_t yarixamp_queue_peek(YarixAmpQueue *, bool repeat, bool availableOnly);
intptr_t yarixamp_queue_advance(YarixAmpQueue *, bool back, bool repeat, double morph, uint64_t seed);
uint8_t yarixamp_player_status(const YarixAmpPlayer *); // stopped, playing, paused
bool yarixamp_player_play(const YarixAmpPlayer *);
bool yarixamp_player_pause(const YarixAmpPlayer *);
bool yarixamp_player_stop(const YarixAmpPlayer *);
float yarixamp_player_volume(const YarixAmpPlayer *);
void yarixamp_player_set_volume(const YarixAmpPlayer *, float);
void yarixamp_player_balance(const YarixAmpPlayer *, float);
void yarixamp_player_eq(const YarixAmpPlayer *, size_t index, float db);
void yarixamp_player_preamp(const YarixAmpPlayer *, float db);
void yarixamp_player_eq_enabled(const YarixAmpPlayer *, bool);
void yarixamp_player_reverb(const YarixAmpPlayer *, float percent, uint32_t preset);
float yarixamp_player_speed(const YarixAmpPlayer *, float rate, float pitch);
double yarixamp_seek_target(double seconds, double duration, bool live);
void yarixamp_graph_render(YarixAmpGraph *, const YarixAmpMix *, float *buses[3][2], uint32_t frames, bool reset, YarixAmpPluginProcess plugin, void *context, void *output);
void yarixamp_monitor(const YarixAmpMix *, bool enabled);
bool yarixamp_monitor_read(const YarixAmpMix *, float *left, float *right, size_t frames);

void yarixamp_video_tiles(unsigned, unsigned, bool, int, void *,
    void (*)(void *, unsigned, unsigned, unsigned, unsigned, unsigned, unsigned));
