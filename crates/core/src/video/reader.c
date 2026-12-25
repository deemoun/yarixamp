// Only a seekable file supplied by Rust. No filename, URL or child input.
#include <libavformat/avformat.h>
#include <libavcodec/avcodec.h>
#include <libavutil/cpu.h>
#include <libswscale/swscale.h>
#include <libswresample/swresample.h>
#include <string.h>
#ifdef SYSTEM_MEDIA
#include "system.h"
#endif

static int supported(enum AVCodecID id) {
#ifdef SYSTEM_MEDIA
    if (id==AV_CODEC_ID_H264 || id==AV_CODEC_ID_HEVC || id==AV_CODEC_ID_AAC) return 1;
#endif
    return avcodec_find_decoder(id)!=NULL;
}

int ya_codec_policy(void) {
    void *input=NULL, *output=NULL;
    return !avio_enum_protocols(&input,0) && !avio_enum_protocols(&output,1)
        && strcmp(avcodec_license(),"LGPL version 2.1 or later")==0
        && strcmp(avformat_license(),avcodec_license())==0
        && !avcodec_find_decoder(AV_CODEC_ID_HEVC) && !avcodec_find_decoder(AV_CODEC_ID_H264)
        && !avcodec_find_decoder(AV_CODEC_ID_AAC) && !avcodec_find_decoder(AV_CODEC_ID_MPEG4)
        && avcodec_find_decoder(AV_CODEC_ID_MJPEG) && avcodec_find_decoder(AV_CODEC_ID_VP8)
        && avcodec_find_decoder(AV_CODEC_ID_MP3) && av_find_input_format("matroska")
        && av_find_input_format("avi") && av_find_input_format("mov");
}

typedef struct {
    AVFormatContext *fmt;
    AVIOContext *io;
    AVCodecContext *codec;
    AVFrame *frame, *picture;
    AVPacket *pkt;
    struct SwsContext *scale;
    SwrContext *mix;
    int index;
    double origin;
#ifdef SYSTEM_MEDIA
    SystemReader *system;
    uint8_t *sample, *held;
    int capacity, size, width, height;
#endif
} Reader;

static int deny_open(AVFormatContext *s, AVIOContext **pb, const char *url, int flags, AVDictionary **opts) {
    (void)s; (void)pb; (void)url; (void)flags; (void)opts;
    return AVERROR(EACCES);
}

void ya_close(Reader *r) {
    if (!r) return;
#ifdef SYSTEM_MEDIA
    if (r->system) sys_close(r->system);
    av_free(r->sample);
    av_free(r->held);
#endif
    avcodec_free_context(&r->codec);
    av_frame_free(&r->frame);
    av_frame_free(&r->picture);
    av_packet_free(&r->pkt);
    avformat_close_input(&r->fmt);
    if (r->io) av_freep(&r->io->buffer);
    avio_context_free(&r->io);
    sws_freeContext(r->scale);
    swr_free(&r->mix);
    av_free(r);
}

Reader *ya_open(void *file, const void *local, int (*read_fn)(void *, uint8_t *, int),
                int64_t (*seek_fn)(void *, int64_t, int), int audio, int selected, double *duration) {
    Reader *r=av_mallocz(sizeof(*r));
    if (!r) return NULL;
    r->fmt=avformat_alloc_context();
    r->pkt=av_packet_alloc();
    r->frame=av_frame_alloc();
    r->picture=av_frame_alloc();
    if (!r->fmt || !r->pkt || !r->frame || !r->picture) goto fail;
    uint8_t *buffer=av_malloc(65536);
    if (!buffer) goto fail;
    r->io=avio_alloc_context(buffer,65536,0,file,read_fn,NULL,seek_fn);
    if (!r->io) { av_free(buffer); goto fail; }
    r->fmt->pb=r->io;
    r->fmt->flags|=AVFMT_FLAG_CUSTOM_IO;
    r->fmt->io_open=deny_open;
    r->fmt->max_streams=256;
    if (avformat_open_input(&r->fmt,NULL,NULL,NULL)<0 || avformat_find_stream_info(r->fmt,NULL)<0) goto fail;
    *duration=r->fmt->duration/(double)AV_TIME_BASE;
    if (*duration<=0 || *duration>1e9) goto fail;
    if (r->fmt->start_time!=AV_NOPTS_VALUE) r->origin=r->fmt->start_time/(double)AV_TIME_BASE;
    int has_audio=0, video=-1;
    r->index=-1;
    for (unsigned i=0;i<r->fmt->nb_streams;i++) {
        AVStream *st=r->fmt->streams[i];
        AVCodecParameters *par=st->codecpar;
        if (par->codec_type==AVMEDIA_TYPE_AUDIO) {
            has_audio=1;
            if (audio && r->index<0 && (selected<0 || (int)i==selected) && supported(par->codec_id))
                r->index=(int)i;
        }
        if (video<0 && par->codec_type==AVMEDIA_TYPE_VIDEO && !(st->disposition&AV_DISPOSITION_ATTACHED_PIC)
            && supported(par->codec_id)) video=(int)i;
    }
    if (audio==2) {
        if (r->index<0 || r->fmt->streams[r->index]->codecpar->codec_id!=AV_CODEC_ID_AAC) goto fail;
    } else if (video<0) goto fail;
    if (!audio) r->index=video;
    if (r->index<0) {
        if (has_audio || selected>=0) goto fail;
        return r;
    }
    AVCodecParameters *par=r->fmt->streams[r->index]->codecpar;
    const AVCodec *decoder=avcodec_find_decoder(par->codec_id);
#ifdef SYSTEM_MEDIA
    if (!decoder) {
        enum SystemCodec id=audio ? SYS_AAC : par->codec_id==AV_CODEC_ID_H264 ? SYS_AVC : SYS_HEVC;
        int ordinal=0;
        for (int i=0;i<r->index;i++)
            if (r->fmt->streams[i]->codecpar->codec_type==par->codec_type) ordinal++;
        if (!audio) {
            if (par->width<1 || par->width>4096 || par->height<1 || par->height>2304) goto fail;
            r->width=par->width;
            r->height=par->height;
        }
        r->capacity=audio ? 65536*sizeof(float) : r->width*r->height*4;
        r->sample=av_malloc(r->capacity);
        if (!audio) r->held=av_malloc(r->capacity);
        if (!r->sample || (!audio && !r->held)) goto fail;
        r->system=sys_open(local,id,r->fmt->iformat->name,ordinal,r->width,r->height,duration);
        if (!r->system || !(*duration>0 && *duration<=1e9)) goto fail;
        return r;
    }
#else
    (void)local;
#endif
    r->codec=avcodec_alloc_context3(decoder);
    if (!r->codec || avcodec_parameters_to_context(r->codec,par)<0) goto fail;
    // Bound frame buffering while giving UHD software decoding more parallelism.
    r->codec->thread_count=(!audio && par->width>=3840) ? FFMIN(av_cpu_count(),4) : 2;
    r->codec->max_pixels=4096*2304;
    if (avcodec_open2(r->codec,decoder,NULL)<0) goto fail;
    return r;
fail:
    ya_close(r);
    return NULL;
}

int ya_track(Reader *r, int subtitles, int i, const char **title, const char **lang) {
    if ((unsigned)i>=r->fmt->nb_streams) return -1;
    AVStream *st=r->fmt->streams[i];
    if (subtitles) {
        if (st->codecpar->codec_id!=AV_CODEC_ID_SUBRIP) return 0;
    } else if (st->codecpar->codec_type!=AVMEDIA_TYPE_AUDIO || !supported(st->codecpar->codec_id)) return 0;
    const AVDictionaryEntry *name=av_dict_get(st->metadata,"title",NULL,0);
    const AVDictionaryEntry *language=av_dict_get(st->metadata,"language",NULL,0);
    *title=name? name->value:avcodec_get_name(st->codecpar->codec_id);
    *lang=language?language->value:"";
    return 1;
}

int ya_seek(Reader *r,double seconds) {
#ifdef SYSTEM_MEDIA
    if (r->system) {
        swr_free(&r->mix);
        return sys_seek(r->system,seconds);
    }
#endif
    if (!r->codec) return 0;
    int64_t ts=(int64_t)((seconds+r->origin)*AV_TIME_BASE);
    if (av_seek_frame(r->fmt,-1,ts,AVSEEK_FLAG_BACKWARD)<0) return -1;
    avcodec_flush_buffers(r->codec);
    swr_free(&r->mix);
    return 0;
}

const uint8_t *ya_subrip(Reader *r,int *id,int *size,double *start,double *duration) {
    const AVPacket *pkt=r->pkt;
    double tick=av_q2d(r->fmt->streams[pkt->stream_index]->time_base);
    *id=pkt->stream_index;
    *size=pkt->size;
    *start=pkt->pts*tick-r->origin;
    *duration=pkt->duration*tick;
    return pkt->data;
}

int ya_next(Reader *r,double *pts,int *width,int *height) {
#ifdef SYSTEM_MEDIA
    if (r->system) {
        r->size=sys_next(r->system,pts,r->sample,r->capacity);
        if (r->size<=0) return r->size;
        *width=r->width;
        *height=r->height;
        if (r->size>r->capacity || (r->width && r->size!=r->capacity)) return -1;
        return 1;
    }
#endif
    if (!r->codec) return 0;
    for (;;) {
        int ret=avcodec_receive_frame(r->codec,r->frame);
        if (ret==AVERROR_EOF) return 0;
        if (ret==0) {
            AVFrame *f=r->frame;
            if (f->best_effort_timestamp==AV_NOPTS_VALUE) return -1;
            *pts=f->best_effort_timestamp*av_q2d(r->fmt->streams[r->index]->time_base)-r->origin;
            *width=f->width;
            *height=f->height;
            return 1;
        }
        if (ret!=AVERROR(EAGAIN)) return -1;
        do {
            av_packet_unref(r->pkt);
            ret=av_read_frame(r->fmt,r->pkt);
            if (ret>=0 && r->codec->codec_type==AVMEDIA_TYPE_VIDEO &&
                r->fmt->streams[r->pkt->stream_index]->codecpar->codec_id==AV_CODEC_ID_SUBRIP &&
                r->pkt->pts!=AV_NOPTS_VALUE && r->pkt->duration>0) return 2;
        } while (ret>=0 && r->pkt->stream_index!=r->index);
        if (ret<0 && ret!=AVERROR_EOF) return -1;
        if (avcodec_send_packet(r->codec,ret<0?NULL:r->pkt)<0) return -1;
    }
}

void ya_hold(Reader *r) {
#ifdef SYSTEM_MEDIA
    if (r->system) {
        FFSWAP(uint8_t *,r->sample,r->held);
        return;
    }
#endif
    av_frame_unref(r->picture);
    av_frame_move_ref(r->picture,r->frame);
}

int ya_pixels(Reader *r,uint8_t *dst) {
#ifdef SYSTEM_MEDIA
    if (r->system) {
        memcpy(dst,r->held,r->capacity);
        return r->height;
    }
#endif
    AVFrame *f=r->picture;
    r->scale=sws_getCachedContext(r->scale,f->width,f->height,f->format,
        f->width,f->height,AV_PIX_FMT_BGR0,SWS_BILINEAR,NULL,NULL,NULL);
    if (!r->scale) return -1;
    const int *matrix=sws_getCoefficients(f->colorspace==AVCOL_SPC_BT709?SWS_CS_ITU709:SWS_CS_DEFAULT);
    sws_setColorspaceDetails(r->scale,matrix,f->color_range==AVCOL_RANGE_JPEG,matrix,1,0,65536,65536);
    uint8_t *planes[4]={dst,NULL,NULL,NULL};
    int lines[4]={4*f->width,0,0,0};
    return sws_scale(r->scale,(const uint8_t *const *)f->data,f->linesize,0,f->height,planes,lines);
}

int ya_pcm(Reader *r,float *dst,int frames) {
    AVFrame *f=r->frame;
#ifdef SYSTEM_MEDIA
    if (r->system) {
        if (r->size<=0 || r->width) return -2;
#ifdef _WIN32
        int rate, channels;
        int bits=sys_audio_format(r->system,&rate,&channels);
        if (channels<1 || channels>8 || (bits!=16 && bits!=32)) return -3;
        int stride=channels*(bits/8);
        if (r->size%stride) {
            av_log(NULL,AV_LOG_ERROR,"Invalid PCM block: %d bytes, %d channels, %d bits, %d Hz\n",
                   r->size,channels,bits,rate);
            return -4;
        }
        int format=bits==16 ? AV_SAMPLE_FMT_S16 : AV_SAMPLE_FMT_FLT;
        if (rate!=f->sample_rate || channels!=f->ch_layout.nb_channels || format!=f->format) {
            swr_free(&r->mix);
            av_frame_unref(f);
            f->format=format;
            f->sample_rate=rate;
            av_channel_layout_default(&f->ch_layout,channels);
        }
        f->data[0]=r->sample;
        f->linesize[0]=r->size;
        f->nb_samples=r->size/stride;
#else
        if (r->size>frames*8 || r->size%8) return -1;
        memcpy(dst,r->sample,r->size);
        return r->size/8;
#endif
    }
#endif
    if (f->ch_layout.order==AV_CHANNEL_ORDER_UNSPEC)
        av_channel_layout_default(&f->ch_layout,f->ch_layout.nb_channels);
    if (!r->mix) {
        AVChannelLayout stereo=AV_CHANNEL_LAYOUT_STEREO;
        int status=swr_alloc_set_opts2(&r->mix,&stereo,AV_SAMPLE_FMT_FLT,48000,&f->ch_layout,
                f->format,f->sample_rate,0,NULL);
        if (status<0) return status;
        status=swr_init(r->mix);
        if (status<0) return status;
    }
    // A size request must not consume the input before Rust retries the same packet.
    int required=swr_get_out_samples(r->mix,f->nb_samples);
    if (required<0 || required>frames) return required;
    AVFrame out={0};
    out.data[0]=(uint8_t *)dst;
    out.extended_data=out.data;
    out.linesize[0]=frames*8;
    out.format=AV_SAMPLE_FMT_FLT;
    out.sample_rate=48000;
    av_channel_layout_default(&out.ch_layout,2);
    out.nb_samples=frames;
    int status=swr_convert_frame(r->mix,&out,f);
    return status<0 ? status : out.nb_samples;
}
