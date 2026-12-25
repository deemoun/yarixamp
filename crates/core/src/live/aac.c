#include <AudioToolbox/AudioToolbox.h>
#include <stdlib.h>

typedef struct {
    AudioConverterRef converter;
    UInt32 rate, channels;
    const uint8_t *data;
    AudioStreamPacketDescription desc;
    int draining;
} RadioAAC;

void radio_aac_close(RadioAAC *r) {
    if (r->converter) AudioConverterDispose(r->converter);
    free(r);
}

RadioAAC *radio_aac_open(UInt32 rate, UInt32 channels, UInt16 config) {
    RadioAAC *r=calloc(1,sizeof(*r));
    if (!r) return NULL;
    AudioStreamBasicDescription in={rate,kAudioFormatMPEG4AAC,kMPEG4Object_AAC_LC,0,1024,0,channels,0,0};
    AudioStreamBasicDescription out={rate,kAudioFormatLinearPCM,kAudioFormatFlagsNativeFloatPacked,
        4*channels,1,4*channels,channels,32,0};
    (void)config;
    if (AudioConverterNew(&in,&out,&r->converter)) {
        radio_aac_close(r);
        return NULL;
    }
    r->rate=rate;
    r->channels=channels;
    return r;
}

static OSStatus supply(AudioConverterRef converter,UInt32 *count,AudioBufferList *buffers,
                       AudioStreamPacketDescription **descriptions,void *ctx) {
    (void)converter;
    RadioAAC *r=ctx;
    if (!r->data) {
        *count=0;
        return r->draining ? noErr : 'more';
    }
    *count=1;
    buffers->mNumberBuffers=1;
    buffers->mBuffers[0]=(AudioBuffer){r->channels,r->desc.mDataByteSize,(void *)r->data};
    if (descriptions) *descriptions=&r->desc;
    r->data=NULL;
    return noErr;
}

int radio_aac_decode(RadioAAC *r,const uint8_t *packet,int len,float *pcm,int capacity,
                     UInt32 *rate,UInt32 *channels) {
    r->draining=!len;
    if (len) {
        int offset=(packet[1]&1)?7:9;
        if (len<=offset) return -1;
        r->desc=(AudioStreamPacketDescription){0,0,len-offset};
        r->data=packet+offset;
    }
    AudioBufferList output={1,{{r->channels,capacity*4,pcm}}};
    UInt32 frames=capacity/r->channels;
    OSStatus err=AudioConverterFillComplexBuffer(r->converter,supply,r,&frames,&output,NULL);
    *rate=r->rate;
    *channels=r->channels;
    return (err && err!='more') || r->data ? -1 : (int)(frames*r->channels);
}
