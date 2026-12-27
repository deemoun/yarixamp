// Windows x64 driver ABIs. No SDK sources or driver binaries are bundled.
#define NOMINMAX
#include <windows.h>
#include <audioclient.h>
#include <mmdeviceapi.h>
#include <wrl/client.h>
#include <atomic>
#include <cmath>
#include <cstdint>
#include <new>
using Microsoft::WRL::ComPtr;

extern "C" void yarix_asio_devices(void *ctx, void (*add)(void*, const wchar_t*, size_t)) {
    HKEY key;
    if (RegOpenKeyExW(HKEY_LOCAL_MACHINE, L"SOFTWARE\\ASIO", 0, KEY_READ, &key)) return;
    wchar_t name[256];
    for (DWORD i = 0; i < 1024; ++i) {
        DWORD n = 256;
        if (RegEnumKeyExW(key, i, name, &n, nullptr, nullptr, nullptr, nullptr)) break;
        add(ctx, name, n);
    }
    RegCloseKey(key);
}

// Only the little-endian output formats used by Windows audio drivers.
enum Sample { I16=16, I24=17, I32=18, F32=19, F64=20, I32_16=24, I32_18, I32_20, I32_24 };
struct Channel {long index,input,active,group,type; char name[32];};
struct Buffer {long input,index; void *half[2];};
struct Callbacks {
    void (*swap)(long,long);
    void (*rateChanged)(double);
    long (*message)(long,long,void*,double*);
    void *(*timed)(void*,long,long);
};
struct Asio : IUnknown {
    virtual long init(void*)=0;
    virtual void name(char*)=0;
    virtual long version()=0;
    virtual void error(char*)=0;
    virtual long start()=0;
    virtual long stop()=0;
    virtual long channels(long*,long*)=0;
    virtual long latency(long*,long*)=0;
    virtual long bufferSize(long*,long*,long*,long*)=0;
    virtual long canRate(double)=0;
    virtual long getRate(double*)=0;
    virtual long setRate(double)=0;
    virtual long clocks(void*,long*)=0;
    virtual long setClock(long)=0;
    virtual long position(void*,void*)=0;
    virtual long channelInfo(Channel*)=0;
    virtual long create(Buffer*,long,long,Callbacks*)=0;
    virtual long dispose()=0;
    virtual long panel()=0;
    virtual long future(long,void*)=0;
    virtual long outputReady()=0;
};

struct Direct {
    void *source;
    float (*pull)(void*);
    ComPtr<IAudioClient> client;
    ComPtr<IAudioRenderClient> render;
    ComPtr<Asio> asio;
    Buffer buffers[2]{};
    Callbacks callbacks{};
    UINT32 frames=0;
    std::atomic<ULONGLONG> progress{0};
    ULONGLONG timeout=0;
    int type=0;
    bool started=false, created=false, post=false;
    void write(void *data, size_t i) {
        double v=pull(source);
        if (!std::isfinite(v)) v=0;
        v=v < -1 ? -1 : v > 1 ? 1 : v;
        if (type==F32) {static_cast<float*>(data)[i]=float(v); return;}
        if (type==F64) {static_cast<double*>(data)[i]=v; return;}
        const int bits=type==I16?16:type==I24?24:type==I32?32:type==I32_24?24:16+2*(type-I32_16);
        const int64_t unit=int64_t(1)<<(bits-1);
        int64_t sample=std::llround(v*unit);
        if (sample>=unit) sample=unit-1;
        if (type==I16) static_cast<int16_t*>(data)[i]=int16_t(sample);
        else if (type==I24) memcpy(static_cast<BYTE*>(data)+i*3,&sample,3);
        else static_cast<int32_t*>(data)[i]=int32_t(sample);
    }
};

static HRESULT wasapi(Direct *d,const wchar_t *id,UINT32 hz,bool exact) {
    ComPtr<IMMDeviceEnumerator> enumerator;
    HRESULT hr=CoCreateInstance(__uuidof(MMDeviceEnumerator),nullptr,CLSCTX_INPROC_SERVER,IID_PPV_ARGS(&enumerator));
    if (FAILED(hr)) return hr;
    ComPtr<IMMDevice> device;
    hr=*id ? enumerator->GetDevice(id,&device) : enumerator->GetDefaultAudioEndpoint(eRender,eConsole,&device);
    if (FAILED(hr)) return hr;
    hr=device->Activate(__uuidof(IAudioClient),CLSCTX_ALL,nullptr,reinterpret_cast<void**>(d->client.GetAddressOf()));
    if (FAILED(hr)) return hr;
    WAVEFORMATEXTENSIBLE fmt{};
    auto &f=fmt.Format;
    f.nChannels=2;
    f.nSamplesPerSec=hz;
    fmt.dwChannelMask=3;
    const int types[]={I32,I32_24,I24,F32,I16};
    for (int t:types) {
        if (exact && t==I16) continue;
        f.wFormatTag=WAVE_FORMAT_EXTENSIBLE;
        f.cbSize=sizeof(fmt)-sizeof(f);
        f.wBitsPerSample=t==I16?16:t==I24?24:32;
        f.nBlockAlign=f.wBitsPerSample/4;
        f.nAvgBytesPerSec=hz*f.nBlockAlign;
        fmt.Samples.wValidBitsPerSample=t==I32_24?24:f.wBitsPerSample;
        fmt.SubFormat=GUID{t==F32?3u:1u,0,0x10,{0x80,0,0,0xaa,0,0x38,0x9b,0x71}};
        if (d->client->IsFormatSupported(AUDCLNT_SHAREMODE_EXCLUSIVE,&f,nullptr)!=S_OK) {
            if (t==I32_24) continue;
            f.wFormatTag=t==F32?WAVE_FORMAT_IEEE_FLOAT:WAVE_FORMAT_PCM;
            f.cbSize=0;
            if (d->client->IsFormatSupported(AUDCLNT_SHAREMODE_EXCLUSIVE,&f,nullptr)!=S_OK) continue;
        }
        // WAVEFORMATEXTENSIBLE valid bits are left-aligned.
        d->type=t==I32_24?I32:t;
        break;
    }
    if (!d->type) return AUDCLNT_E_UNSUPPORTED_FORMAT;
    REFERENCE_TIME period=0;
    hr=d->client->GetDevicePeriod(&period,nullptr);
    if (FAILED(hr)) return hr;
    hr=d->client->Initialize(AUDCLNT_SHAREMODE_EXCLUSIVE,0,period*3,0,&f,nullptr);
    if (hr==AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED) {
        UINT32 aligned;
        if (FAILED(d->client->GetBufferSize(&aligned))) return hr;
        d->client.Reset();
        hr=device->Activate(__uuidof(IAudioClient),CLSCTX_ALL,nullptr,reinterpret_cast<void**>(d->client.GetAddressOf()));
        if (FAILED(hr)) return hr;
        hr=d->client->Initialize(AUDCLNT_SHAREMODE_EXCLUSIVE,0,(10000000LL*aligned+hz/2)/hz,0,&f,nullptr);
    }
    if (FAILED(hr)) return hr;
    if (FAILED(hr=d->client->GetBufferSize(&d->frames))) return hr;
    if (FAILED(hr=d->client->GetService(IID_PPV_ARGS(&d->render)))) return hr;
    BYTE *data;
    if (FAILED(hr=d->render->GetBuffer(d->frames,&data))) return hr;
    if (FAILED(hr=d->render->ReleaseBuffer(d->frames,AUDCLNT_BUFFERFLAGS_SILENT))) return hr;
    return d->client->Start();
}

// ASIO callbacks carry no user pointer. Serialize buffer swaps and teardown.
static SRWLOCK gate=SRWLOCK_INIT;
static Direct *active=nullptr;
static std::atomic<bool> resetRequested{false};
static void swapBuffer(long index,long) {
    if (index<0 || index>1 || !TryAcquireSRWLockExclusive(&gate)) return;
    Direct *d=active;
    if (d && !resetRequested) {
        for (UINT32 i=0;i<d->frames;++i)
            for (auto &buffer:d->buffers) d->write(buffer.half[index],i);
        d->progress=GetTickCount64();
        if (d->post) d->asio->outputReady();
    }
    ReleaseSRWLockExclusive(&gate);
}
static void resetDriver(double) {
    resetRequested=true;
}
static long asioMessage(long selector,long value,void*,double*) {
    if (selector==1) return value==2 || value==3 || value==4;
    if (selector==2) return 2;
    if (selector==3 || selector==4) {resetDriver(0);return 1;}
    return 0;
}
static HRESULT asioOpen(Direct *d,const wchar_t *name,UINT32 hz,bool exact) {
    if (!*name || wcschr(name,L'\\') || wcslen(name)>255) return E_INVALIDARG;
    wchar_t path[280]=L"SOFTWARE\\ASIO\\", cls[64]{};
    wcscat_s(path,280,name);
    DWORD bytes=sizeof(cls);
    auto result=RegGetValueW(HKEY_LOCAL_MACHINE,path,L"CLSID",RRF_RT_REG_SZ,nullptr,cls,&bytes);
    if (result) return HRESULT_FROM_WIN32(result);
    CLSID guid;
    if (*cls!=L'{' || FAILED(CLSIDFromString(cls,&guid))) return E_INVALIDARG;
    HRESULT hr=CoCreateInstance(guid,nullptr,CLSCTX_INPROC_SERVER,guid,reinterpret_cast<void**>(d->asio.GetAddressOf()));
    if (FAILED(hr)) return hr;
    auto driver=d->asio.Get();
    if (!driver->init(GetDesktopWindow())) return E_FAIL;
    long inputs, outputs, low,high,preferred,step;
    double current=0;
    if (driver->channels(&inputs,&outputs) || outputs<2 || driver->getRate(&current)) return E_FAIL;
    if (current!=hz && (driver->canRate(hz) || driver->setRate(hz) || driver->getRate(&current) || current!=hz))
        return AUDCLNT_E_UNSUPPORTED_FORMAT;
    if (driver->bufferSize(&low,&high,&preferred,&step) || preferred<1 || preferred>65536) return E_FAIL;
    d->frames=preferred;
    for (long i=0;i<2;++i) {
        Channel c{};
        c.index=i;
        if (driver->channelInfo(&c) || (i && c.type!=d->type)) return E_FAIL;
        if (!((c.type>=I16 && c.type<=F64) || (c.type>=I32_16 && c.type<=I32_24))) return AUDCLNT_E_UNSUPPORTED_FORMAT;
        if (exact && (c.type==I16 || (c.type>=I32_16 && c.type<I32_24))) return AUDCLNT_E_UNSUPPORTED_FORMAT;
        d->type=c.type;
        d->buffers[i].index=i;
    }
    d->callbacks={swapBuffer,resetDriver,asioMessage,nullptr};
    if (driver->create(d->buffers,2,preferred,&d->callbacks)) return E_FAIL;
    d->created=true;
    for (auto &channel:d->buffers) for (auto ptr:channel.half) if (!ptr) return E_POINTER;
    d->post=driver->outputReady()==0;
    AcquireSRWLockExclusive(&gate);
    bool busy=active!=nullptr;
    if (!busy) {resetRequested=false;active=d;}
    ReleaseSRWLockExclusive(&gate);
    if (busy) return AUDCLNT_E_DEVICE_IN_USE;
    return driver->start()==0 ? S_OK : E_FAIL;
}

extern "C" void yarix_direct_close(Direct *d) {
    if (d->asio) {
        if (d->started) d->asio->stop();
        AcquireSRWLockExclusive(&gate);
        if (active==d) active=nullptr;
        ReleaseSRWLockExclusive(&gate);
        if (d->created) d->asio->dispose();
    } else if (d->started) d->client->Stop();
    delete d;
    CoUninitialize();
}
extern "C" Direct *yarix_direct_open(const wchar_t *id,bool asio,UINT32 rate,bool exact,void *source,float (*pull)(void*),HRESULT *status) {
    *status=CoInitializeEx(nullptr,COINIT_APARTMENTTHREADED);
    if (FAILED(*status)) return nullptr;
    auto d=new(std::nothrow) Direct;
    if (!d) {CoUninitialize();*status=E_OUTOFMEMORY;return nullptr;}
    d->source=source;
    d->pull=pull;
    *status=asio ? asioOpen(d,id,rate,exact) : wasapi(d,id,rate,exact);
    if (FAILED(*status)) {yarix_direct_close(d);return nullptr;}
    // Some drivers stop issuing callbacks on unplug without reporting a reset.
    d->progress=GetTickCount64();
    d->timeout=2000+3000ULL*d->frames/rate;
    d->started=true;
    return d;
}

extern "C" bool yarix_direct_pump(Direct *d) {
    MSG msg;
    while (PeekMessageW(&msg,nullptr,0,0,PM_REMOVE)) {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    const auto last=d->progress.load();
    if (GetTickCount64()-last>d->timeout) return false;
    if (d->asio) {Sleep(5);return !resetRequested;}
    UINT32 used;
    if (FAILED(d->client->GetCurrentPadding(&used)) || used>d->frames) return false;
    UINT32 n=d->frames-used;
    if (n) {
        BYTE *data;
        if (FAILED(d->render->GetBuffer(n,&data))) return false;
        for (size_t i=0;i<size_t(n)*2;++i) d->write(data,i);
        if (FAILED(d->render->ReleaseBuffer(n,0))) return false;
        d->progress=GetTickCount64();
    }
    Sleep(1);
    return true;
}
