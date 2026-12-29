// SPDX-License-Identifier: Apache-2.0
// Modified for Shunying since the 0.3.9 reference. See docs/lineage.json and NOTICE.txt.
// Each enabled source has its own WASAPI client and packet clock.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <mmdeviceapi.h>
#include <audioclient.h>
#include <wrl/client.h>
#include <memory>
#include <new>
#include <cstring>

using Microsoft::WRL::ComPtr;

namespace {
struct AudioInput {
    const UINT32 channels;
    explicit AudioInput(bool mic) : channels(mic ? 1 : 2) {}
    ComPtr<IAudioClient> client;
    ComPtr<IAudioCaptureClient> input;
    bool init(bool mic) {
        ComPtr<IMMDeviceEnumerator> devices;
        ComPtr<IMMDevice> device;
        if (FAILED(CoCreateInstance(__uuidof(MMDeviceEnumerator), nullptr, CLSCTX_ALL,
                                    IID_PPV_ARGS(&devices)))
            || FAILED(devices->GetDefaultAudioEndpoint(mic ? eCapture : eRender, eConsole, &device))
            || FAILED(device->Activate(__uuidof(IAudioClient), CLSCTX_ALL, nullptr, &client)))
            return false;
        const auto stride = static_cast<WORD>(channels * sizeof(float));
        WAVEFORMATEX format = {WAVE_FORMAT_IEEE_FLOAT, static_cast<WORD>(channels), 48000,
                               48000UL * stride, stride, 32, 0};
        DWORD flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        if (!mic) flags |= AUDCLNT_STREAMFLAGS_LOOPBACK;
        return SUCCEEDED(client->Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 10000000,
                                             0, &format, nullptr))
            && SUCCEEDED(client->GetService(IID_PPV_ARGS(&input)))
            && SUCCEEDED(client->Start());
    }
};
}

extern "C" void* shunying_audio_open(bool mic) {
    std::unique_ptr<AudioInput> audio(new (std::nothrow) AudioInput(mic));
    if (!audio || !audio->init(mic)) return nullptr;
    return audio.release();
}

extern "C" int shunying_audio_read(void *handle, float *dst, int capacity) {
    auto& device = *static_cast<AudioInput*>(handle);
    auto& input = device.input;
    const UINT32 channels = device.channels;
    int used = 0;
    while (used < capacity) {
        UINT32 count=0;
        if (FAILED(input->GetNextPacketSize(&count))) return -1;
        if (!count || count > static_cast<UINT32>(capacity-used)/channels) break;
        BYTE *data=nullptr;
        DWORD flags=0;
        if (FAILED(input->GetBuffer(&data,&count,&flags,nullptr,nullptr))) return -1;
        if (count > static_cast<UINT32>(capacity-used)/channels) {
            input->ReleaseBuffer(0);
            break;
        }
        if (flags & AUDCLNT_BUFFERFLAGS_SILENT) std::memset(dst+used,0,count*channels*sizeof(float));
        else std::memcpy(dst+used,data,count*channels*sizeof(float));
        used+=count*channels;
        if (FAILED(input->ReleaseBuffer(count))) return -1;
    }
    return used;
}

extern "C" void shunying_audio_close(void *handle) {
    auto *audio=static_cast<AudioInput*>(handle);
    audio->client->Stop();
    delete audio;
}
