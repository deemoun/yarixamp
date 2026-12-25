// Resolve Media Foundation only when needed, including on Windows N without the Media Feature Pack.
#include "system.h"
#include <windows.h>
#include <mfapi.h>
#include <mferror.h>
#include <mftransform.h>
#include <wmcodecdsp.h>
#include <mfidl.h>
#include <mfreadwrite.h>
#include <wrl/client.h>
#include <new>
#include <cstdio>
using Microsoft::WRL::ComPtr;

struct Apartment {
    HRESULT status=CoInitializeEx(nullptr,COINIT_MULTITHREADED);
    ~Apartment() { if (SUCCEEDED(status)) CoUninitialize(); }
};
static bool ready() {
    thread_local Apartment apartment;
    return SUCCEEDED(apartment.status) || apartment.status==RPC_E_CHANGED_MODE;
}

struct Foundation {
    HMODULE platform=LoadLibraryExW(L"mfplat.dll",nullptr,LOAD_LIBRARY_SEARCH_SYSTEM32);
    HMODULE readwrite=LoadLibraryExW(L"mfreadwrite.dll",nullptr,LOAD_LIBRARY_SEARCH_SYSTEM32);
#define LOAD(module,fn) decltype(&fn) get##fn=module ? reinterpret_cast<decltype(&fn)>(GetProcAddress(module,#fn)) : nullptr
    LOAD(platform,MFStartup);
    LOAD(platform,MFShutdown);
    LOAD(platform,MFCreateFile);
    LOAD(platform,MFCreateAttributes);
    LOAD(platform,MFCreateMediaType);
    LOAD(platform,MFCreateSample);
    LOAD(platform,MFCreateMemoryBuffer);
    LOAD(readwrite,MFCreateSourceReaderFromByteStream);
#undef LOAD
    bool started=getMFStartup && getMFShutdown && getMFCreateFile && getMFCreateAttributes &&
        getMFCreateMediaType && getMFCreateSourceReaderFromByteStream && SUCCEEDED(getMFStartup(MF_VERSION,MFSTARTUP_LITE));
    ~Foundation() { if (started) getMFShutdown(); }
};

static Foundation &foundation() { static Foundation api; return api; }

struct SystemReader {
    ComPtr<IMFSourceReader> reader;
    DWORD index=0;
    int width=0, height=0;
    UINT32 channels=0,rate=0,bits=0;
    bool compatibleOutput() {
        ComPtr<IMFMediaType> actual;
        GUID subtype={};
        if (FAILED(reader->GetCurrentMediaType(index,&actual)) ||
            FAILED(actual->GetGUID(MF_MT_SUBTYPE,&subtype))) return false;
        if (width) {
            UINT64 dimensions=0;
            return subtype==MFVideoFormat_RGB32 &&
                SUCCEEDED(actual->GetUINT64(MF_MT_FRAME_SIZE,&dimensions)) &&
                (dimensions>>32)==static_cast<UINT32>(width) &&
                static_cast<UINT32>(dimensions)==static_cast<UINT32>(height);
        }
        if (FAILED(actual->GetUINT32(MF_MT_AUDIO_NUM_CHANNELS,&channels)) || !channels || channels>8 ||
            FAILED(actual->GetUINT32(MF_MT_AUDIO_SAMPLES_PER_SECOND,&rate)) || rate<8000 || rate>96000 ||
            FAILED(actual->GetUINT32(MF_MT_AUDIO_BITS_PER_SAMPLE,&bits))) return false;
        return (subtype==MFAudioFormat_Float && bits==32) || (subtype==MFAudioFormat_PCM && bits==16);
    }
    bool open(Foundation &mf,const wchar_t *path,SystemCodec codec,int ordinal,double *duration) {
        ComPtr<IMFByteStream> file;
        ComPtr<IMFAttributes> attrs;
        if (FAILED(mf.getMFCreateFile(MF_ACCESSMODE_READ,MF_OPENMODE_FAIL_IF_NOT_EXIST,MF_FILEFLAGS_NONE,path,&file)) ||
            FAILED(mf.getMFCreateAttributes(&attrs,1)) ||
            FAILED(attrs->SetUINT32(MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING,TRUE)) ||
            FAILED(mf.getMFCreateSourceReaderFromByteStream(file.Get(),attrs.Get(),&reader)) ||
            FAILED(reader->SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS,FALSE))) return false;
        const GUID &major=width ? MFMediaType_Video : MFMediaType_Audio;
        for (; index<256; ++index) {
            ComPtr<IMFMediaType> input;
            GUID type={}, subtype={};
            if (FAILED(reader->GetNativeMediaType(index,0,&input))) return false;
            if (FAILED(input->GetGUID(MF_MT_MAJOR_TYPE,&type)) || type!=major || ordinal--!=0) continue;
            if (FAILED(input->GetGUID(MF_MT_SUBTYPE,&subtype))) return false;
            if (codec==SYS_AVC && subtype!=MFVideoFormat_H264 && subtype!=MFVideoFormat_H264_ES) return false;
            if (codec==SYS_HEVC && subtype!=MFVideoFormat_HEVC && subtype!=MFVideoFormat_HEVC_ES) return false;
            if (codec==SYS_AAC && subtype!=MFAudioFormat_AAC && subtype!=MFAudioFormat_ADTS) return false;
            break;
        }
        ComPtr<IMFMediaType> output;
        if (index>=256 || FAILED(reader->SetStreamSelection(index,TRUE)) ||
            FAILED(mf.getMFCreateMediaType(&output)) || FAILED(output->SetGUID(MF_MT_MAJOR_TYPE,major)) ||
            FAILED(output->SetGUID(MF_MT_SUBTYPE,width ? MFVideoFormat_RGB32 : MFAudioFormat_PCM))) return false;
        // HE-AAC can reveal its final rate and channel count only after the first packet.
        if (FAILED(reader->SetCurrentMediaType(index,nullptr,output.Get())) || !compatibleOutput()) return false;
        PROPVARIANT length={};
        if (SUCCEEDED(reader->GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE,MF_PD_DURATION,&length))
            && length.vt==VT_UI8 && length.uhVal.QuadPart>0) *duration=length.uhVal.QuadPart/1e7;
        PropVariantClear(&length);
        return true;
    }
};

SystemReader *sys_open(const void *local,SystemCodec codec,const char *,int ordinal,int width,int height,double *duration) {
    if (!ready()) return nullptr;
    auto &mf=foundation();
    if (!mf.started) return nullptr;
    auto r=new(std::nothrow) SystemReader;
    if (!r) return nullptr;
    r->width=width;
    r->height=height;
    if (r->open(mf,static_cast<const wchar_t *>(local),codec,ordinal,duration)) return r;
    delete r;
    return nullptr;
}

void sys_close(SystemReader *r) { ready(); delete r; }

int sys_audio_format(SystemReader *r,int *rate,int *channels) {
    *rate=static_cast<int>(r->rate);
    *channels=static_cast<int>(r->channels);
    return static_cast<int>(r->bits);
}

int sys_seek(SystemReader *r,double time) {
    PROPVARIANT pos={};
    pos.vt=VT_I8;
    pos.hVal.QuadPart=static_cast<LONGLONG>(time*1e7);
    return ready() && SUCCEEDED(r->reader->SetCurrentPosition(GUID_NULL,pos)) ? 0 : -1;
}

int sys_next(SystemReader *r,double *pts,uint8_t *dst,int capacity) {
    if (!ready()) return -1;
    for (int i=0; i<256; ++i) {
        DWORD flags=0;
        LONGLONG ts=0;
        ComPtr<IMFSample> sample;
        HRESULT resultCode=r->reader->ReadSample(r->index,0,nullptr,&flags,&ts,&sample);
        if (FAILED(resultCode) || (flags & MF_SOURCE_READERF_ERROR)) {
            std::fprintf(stderr,"Media Foundation ReadSample failed (0x%08lx, flags 0x%lx)\n",
                         static_cast<unsigned long>(resultCode),flags);
            return -1;
        }
        // The decoder can refine metadata on its first sample without changing the buffer layout.
        if ((flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED) && !r->compatibleOutput()) {
            std::fprintf(stderr,"Unsupported Media Foundation output (%u Hz, %u channels, %u bits)\n",
                         r->rate,r->channels,r->bits);
            return -1;
        }
        if (flags & MF_SOURCE_READERF_ENDOFSTREAM) return 0;
        if (!sample) continue;
        *pts=ts/1e7;
        ComPtr<IMFMediaBuffer> buffer;
        if (FAILED(sample->ConvertToContiguousBuffer(&buffer))) return -1;
        if (r->width) {
            ComPtr<IMF2DBuffer> image;
            if (SUCCEEDED(buffer.As(&image))) {
                DWORD length=0;
                if (FAILED(image->GetContiguousLength(&length)) || length<static_cast<DWORD>(capacity)) return -1;
                BYTE *top=nullptr;
                LONG stride=0;
                if (FAILED(image->Lock2D(&top,&stride))) return -1;
                if (!top || (stride>-r->width*4 && stride<r->width*4)) {
                    image->Unlock2D();
                    return -1;
                }
                for (int y=0;y<r->height;y++)
                    memcpy(dst+y*r->width*4,top+static_cast<ptrdiff_t>(y)*stride,r->width*4);
                image->Unlock2D();
                return capacity;
            }
        }
        BYTE *data=nullptr;
        DWORD length=0;
        if (FAILED(buffer->Lock(&data,nullptr,&length))) return -1;
        if (!length) {
            buffer->Unlock();
            continue;
        }
        int result=-1;
        if (length<=static_cast<DWORD>(capacity)) {
            if (!r->width) memcpy(dst,data,length);
            else if (length==static_cast<DWORD>(capacity))
                for (int y=0;y<r->height;y++)
                    memcpy(dst+y*r->width*4,data+(r->height-1-y)*r->width*4,r->width*4);
            result=static_cast<int>(length);
        }
        buffer->Unlock();
        return result;
    }
    return -1;
}

// Feed the Microsoft AAC transform complete raw access units. No URL resolver or file staging.
struct RadioAAC {
    ComPtr<IMFTransform> decoder;
    ComPtr<IMFSample> output;
    ComPtr<IMFMediaBuffer> buffer;
    UINT32 rate=0, channels=0, inputRate=0;
    LONGLONG frames=0;
    bool draining=false;

    bool setOutput() {
        for (DWORD i=0;i<32;i++) {
            ComPtr<IMFMediaType> type;
            GUID id={};
            if (FAILED(decoder->GetOutputAvailableType(0,i,&type))) return false;
            if (FAILED(type->GetGUID(MF_MT_SUBTYPE,&id)) || id!=MFAudioFormat_Float ||
                FAILED(type->GetUINT32(MF_MT_AUDIO_NUM_CHANNELS,&channels)) || channels>2 ||
                FAILED(type->GetUINT32(MF_MT_AUDIO_SAMPLES_PER_SECOND,&rate))) continue;
            if (SUCCEEDED(decoder->SetOutputType(0,type.Get(),0))) return true;
        }
        return false;
    }

    bool open(UINT32 hz,UINT32 count,uint16_t config) {
        auto &mf=foundation();
        if (!mf.started || !mf.getMFCreateSample || !mf.getMFCreateMemoryBuffer ||
            FAILED(CoCreateInstance(__uuidof(CMSAACDecMFT),nullptr,CLSCTX_INPROC_SERVER,IID_PPV_ARGS(&decoder)))) return false;
        inputRate=hz;
        ComPtr<IMFMediaType> input;
        // HEAACWAVEINFO after WAVEFORMATEX, followed by AudioSpecificConfig.
        BYTE extra[14]={0,0,0xfe,0,0,0,0,0,0,0,0,0,BYTE(config>>8),BYTE(config)};
        return SUCCEEDED(mf.getMFCreateMediaType(&input)) &&
            SUCCEEDED(input->SetGUID(MF_MT_MAJOR_TYPE,MFMediaType_Audio)) &&
            SUCCEEDED(input->SetGUID(MF_MT_SUBTYPE,MFAudioFormat_AAC)) &&
            SUCCEEDED(input->SetUINT32(MF_MT_AAC_PAYLOAD_TYPE,0)) &&
            SUCCEEDED(input->SetUINT32(MF_MT_AUDIO_NUM_CHANNELS,count)) &&
            SUCCEEDED(input->SetUINT32(MF_MT_AUDIO_SAMPLES_PER_SECOND,hz)) &&
            SUCCEEDED(input->SetUINT32(MF_MT_AUDIO_BITS_PER_SAMPLE,16)) &&
            SUCCEEDED(input->SetBlob(MF_MT_USER_DATA,extra,sizeof(extra))) &&
            SUCCEEDED(decoder->SetInputType(0,input.Get(),0)) && setOutput() &&
            SUCCEEDED(mf.getMFCreateSample(&output)) && SUCCEEDED(mf.getMFCreateMemoryBuffer(65536,&buffer)) &&
            SUCCEEDED(output->AddBuffer(buffer.Get())) &&
            SUCCEEDED(decoder->ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING,0)) &&
            SUCCEEDED(decoder->ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM,0));
    }

    bool feed(const BYTE *packet,int len) {
        auto &mf=foundation();
        ComPtr<IMFSample> sample;
        ComPtr<IMFMediaBuffer> data;
        BYTE *dst=nullptr;
        int skip=(packet[1]&1)?7:9;
        if (len<=skip || FAILED(mf.getMFCreateSample(&sample)) ||
            FAILED(mf.getMFCreateMemoryBuffer(len-skip,&data)) || FAILED(data->Lock(&dst,nullptr,nullptr))) return false;
        memcpy(dst,packet+skip,len-skip);
        data->Unlock();
        LONGLONG start=frames*10000000/inputRate;
        frames+=1024;
        return SUCCEEDED(data->SetCurrentLength(len-skip)) && SUCCEEDED(sample->AddBuffer(data.Get())) &&
            SUCCEEDED(sample->SetSampleTime(start)) && SUCCEEDED(sample->SetSampleDuration(frames*10000000/inputRate-start)) &&
            SUCCEEDED(decoder->ProcessInput(0,sample.Get(),0));
    }
};

extern "C" RadioAAC *radio_aac_open(uint32_t rate,uint32_t channels,uint16_t config) {
    if (!ready()) return nullptr;
    auto r=new(std::nothrow) RadioAAC;
    if (r && r->open(rate,channels,config)) return r;
    delete r;
    return nullptr;
}
extern "C" void radio_aac_close(RadioAAC *r) { delete r; }
extern "C" int radio_aac_decode(RadioAAC *r,const BYTE *packet,int len,float *pcm,int capacity,
                               uint32_t *rate,uint32_t *channels) {
    if (len) {
        if (!r->feed(packet,len)) return -1;
    } else if (!r->draining) {
        r->draining=true;
        r->decoder->ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM,0);
        r->decoder->ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN,0);
    }
    for (int attempt=0;attempt<2;attempt++) {
        DWORD flags=0;
        MFT_OUTPUT_DATA_BUFFER out={0,r->output.Get(),0,nullptr};
        r->buffer->SetCurrentLength(0);
        HRESULT status=r->decoder->ProcessOutput(0,1,&out,&flags);
        if (out.pEvents) out.pEvents->Release();
        if (status==MF_E_TRANSFORM_NEED_MORE_INPUT) return 0;
        if (status==MF_E_TRANSFORM_STREAM_CHANGE && r->setOutput()) continue;
        BYTE *data=nullptr;
        DWORD bytes=0;
        if (FAILED(status) || FAILED(r->buffer->Lock(&data,nullptr,&bytes))) return -1;
        int n=-1;
        if (bytes<=capacity*sizeof(float) && bytes%sizeof(float)==0) {
            memcpy(pcm,data,bytes);
            n=static_cast<int>(bytes/sizeof(float));
        }
        r->buffer->Unlock();
        *rate=r->rate;
        *channels=r->channels;
        return n;
    }
    return -1;
}
