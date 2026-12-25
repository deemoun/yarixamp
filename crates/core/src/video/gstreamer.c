// Optional runtime. Resolve the installed GStreamer API without linking it into the AppImage.
#include "system.h"
#include <gst/gst.h>
#include <gst/app/gstappsink.h>
#include <gst/app/gstappsrc.h>
#include <dlfcn.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define FUNCTIONS(X) \
    X(gst_init_check) X(gst_parse_launch) X(gst_bin_get_by_name) X(gst_element_set_state) \
    X(gst_element_get_state) X(gst_element_seek_simple) X(gst_element_query_duration) \
    X(gst_app_sink_try_pull_sample) X(gst_app_sink_is_eos) X(gst_sample_get_buffer) \
    X(gst_sample_get_segment) X(gst_segment_to_stream_time) X(gst_buffer_extract) \
    X(gst_buffer_new_allocate) X(gst_buffer_fill) X(gst_app_src_push_buffer) \
    X(gst_app_src_get_current_level_bytes) X(gst_app_src_end_of_stream) \
    X(gst_buffer_get_size) X(gst_mini_object_unref) X(gst_object_unref) X(g_error_free)
#define DECLARE(fn) static __typeof__(&fn) p_##fn;
FUNCTIONS(DECLARE)
static pthread_once_t once=PTHREAD_ONCE_INIT;
static int available;

static void load(void) {
    void *lib=dlopen("libgstapp-1.0.so.0",RTLD_NOW|RTLD_LOCAL);
    if (!lib) return;
#define RESOLVE(fn) if (!(p_##fn=dlsym(lib,#fn))) return;
    FUNCTIONS(RESOLVE)
    available=p_gst_init_check(NULL,NULL,NULL);
}

struct SystemReader {
    GstElement *pipeline;
    GstAppSink *sink;
    GstAppSrc *source;
    int draining;
};

void sys_close(SystemReader *r) {
    if (r->source) p_gst_object_unref(r->source);
    if (r->sink) p_gst_object_unref(r->sink);
    if (r->pipeline) {
        p_gst_element_set_state(r->pipeline,GST_STATE_NULL);
        p_gst_object_unref(r->pipeline);
    }
    free(r);
}

static SystemReader *launch(const char *pipeline,double *duration);

SystemReader *sys_open(const void *local, enum SystemCodec codec, const char *container,
                       int ordinal, int width, int height, double *duration) {
    pthread_once(&once,load);
    if (!available) return NULL;
    // Only trusted pipeline fragments and numeric values enter the parser.
    char input[128], output[160], pipeline[640];
    int audio=codec==SYS_AAC;
    if (!strcmp(container,"aac")) {
        if (!audio) return NULL;
        strcpy(input,"aacparse");
    } else {
        const char *demux=!strncmp(container,"mov,",4) ? "qtdemux" :
            !strncmp(container,"matroska",8) ? "matroskademux" :
            !strcmp(container,"avi") ? "avidemux" : NULL;
        if (!demux) return NULL;
        snprintf(input,sizeof(input),"%s name=d d.%s_%u",demux,audio?"audio":"video",ordinal);
    }
    if (audio)
        strcpy(output,"audioconvert ! audioresample ! audio/x-raw,format=F32LE,layout=interleaved,rate=48000,channels=2");
    else
        snprintf(output,sizeof(output),"videoconvert ! video/x-raw,format=BGRx,width=%d,height=%d",width,height);
    snprintf(pipeline,sizeof(pipeline),
        "filesrc location=/proc/self/fd/%d ! %s ! %s ! decodebin ! %s ! appsink name=out sync=false max-buffers=2",
        *(const int *)local,input,audio?"audio/mpeg,mpegversion=4":codec==SYS_HEVC?"video/x-h265":"video/x-h264",output);
    return launch(pipeline,duration);
}

static SystemReader *launch(const char *pipeline,double *duration) {
    SystemReader *r=calloc(1,sizeof(*r));
    if (!r) return NULL;
    GError *error=NULL;
    r->pipeline=p_gst_parse_launch(pipeline,&error);
    if (error) { p_g_error_free(error); goto fail; }
    if (!r->pipeline) goto fail;
    r->sink=(GstAppSink *)p_gst_bin_get_by_name((GstBin *)r->pipeline,"out");
    if (!r->sink || p_gst_element_set_state(r->pipeline,GST_STATE_PLAYING)==GST_STATE_CHANGE_FAILURE) goto fail;
    if (!duration) {
        r->source=(GstAppSrc *)p_gst_bin_get_by_name((GstBin *)r->pipeline,"in");
        if (!r->source) goto fail;
        return r;
    }
    if (p_gst_element_get_state(r->pipeline,NULL,NULL,5*GST_SECOND)!=GST_STATE_CHANGE_SUCCESS) goto fail;
    gint64 ns=0;
    if (p_gst_element_query_duration(r->pipeline,GST_FORMAT_TIME,&ns) && ns>0)
        *duration=(double)ns/GST_SECOND;
    return r;
fail:
    sys_close(r);
    return NULL;
}

int sys_seek(SystemReader *r,double time) {
    return p_gst_element_seek_simple(r->pipeline,GST_FORMAT_TIME,GST_SEEK_FLAG_FLUSH|GST_SEEK_FLAG_ACCURATE,
                                     (gint64)(time*GST_SECOND)) ? 0 : -1;
}

int sys_next(SystemReader *r,double *pts,uint8_t *dst,int capacity) {
    GstSample *sample=p_gst_app_sink_try_pull_sample(r->sink,5*GST_SECOND);
    if (!sample) return p_gst_app_sink_is_eos(r->sink) ? 0 : -1;
    GstBuffer *buf=p_gst_sample_get_buffer(sample);
    GstSegment *segment=p_gst_sample_get_segment(sample);
    int result=-1;
    if (buf && segment && GST_BUFFER_PTS_IS_VALID(buf)) {
        guint64 ns=p_gst_segment_to_stream_time(segment,GST_FORMAT_TIME,GST_BUFFER_PTS(buf));
        gsize size=p_gst_buffer_get_size(buf);
        if (GST_CLOCK_TIME_IS_VALID(ns) && size && size<=(gsize)capacity &&
            p_gst_buffer_extract(buf,0,dst,size)==size) {
            *pts=(double)ns/GST_SECOND;
            result=(int)size;
        }
    }
    p_gst_mini_object_unref((GstMiniObject *)sample);
    return result;
}

SystemReader *radio_aac_open(uint32_t rate,uint32_t channels,uint16_t config) {
    (void)rate; (void)channels; (void)config;
    pthread_once(&once,load);
    if (!available) return NULL;
    return launch("appsrc name=in format=time caps=audio/mpeg,mpegversion=4,stream-format=adts "
                  "! aacparse ! decodebin ! audioconvert ! audioresample "
                  "! audio/x-raw,format=F32LE,layout=interleaved,rate=48000,channels=2 "
                  "! appsink name=out sync=false max-buffers=4",NULL);
}

int radio_aac_decode(SystemReader *r,const uint8_t *packet,int len,float *pcm,int capacity,
                     uint32_t *rate,uint32_t *channels) {
    if (len) {
        if (p_gst_app_src_get_current_level_bytes(r->source)>256*1024) return -1;
        GstBuffer *input=p_gst_buffer_new_allocate(NULL,len,NULL);
        if (!input) return -1;
        if (p_gst_buffer_fill(input,0,packet,len)!=(gsize)len) {
            p_gst_mini_object_unref((GstMiniObject *)input);
            return -1;
        }
        if (p_gst_app_src_push_buffer(r->source,input)!=GST_FLOW_OK) return -1;
    } else if (!r->draining) {
        r->draining=1;
        if (p_gst_app_src_end_of_stream(r->source)!=GST_FLOW_OK) return -1;
    }
    GstSample *sample=p_gst_app_sink_try_pull_sample(r->sink,len?10*GST_MSECOND:2*GST_SECOND);
    if (!sample) return !len || !p_gst_app_sink_is_eos(r->sink) ? 0 : -1;
    GstBuffer *buf=p_gst_sample_get_buffer(sample);
    gsize bytes=buf?p_gst_buffer_get_size(buf):0;
    int n=-1;
    if (bytes && bytes%8==0 && bytes<=capacity*sizeof(float) && p_gst_buffer_extract(buf,0,pcm,bytes)==bytes)
        n=(int)(bytes/sizeof(float));
    p_gst_mini_object_unref((GstMiniObject *)sample);
    *rate=48000;
    *channels=2;
    return n;
}

void radio_aac_close(SystemReader *r) { sys_close(r); }
