// SPDX-License-Identifier: Apache-2.0
// Modified for Shunying since the 0.3.9 reference. See docs/lineage.json and NOTICE.txt.
// Convert just the selected rectangle before transferring data to the encoder.
// All COM objects and shaders are scoped to one recording worker.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <d3d11.h>
#include <d3dcompiler.h>
#include <wrl/client.h>
#include <memory>
#include <new>
#include <cstring>

namespace {
using Microsoft::WRL::ComPtr;
constexpr char code[] =
#include "video_gpu.hlsl"
;

struct Layout {
    UINT w, h, width, height;
    float white;
    UINT reserved[3];
};

struct Converter {
    ComPtr<ID3D11DeviceContext> context;
    ComPtr<ID3D11Texture2D> crop;
    ComPtr<ID3D11ShaderResourceView> input;
    ComPtr<ID3D11Buffer> layout, pixels, staging, peak;
    ComPtr<ID3D11UnorderedAccessView> output, flag;
    ComPtr<ID3D11ComputeShader> pack, detect;
    UINT bytes, groupsX, groupsY;

    bool init(ID3D11Device* device, const Layout& shape, bool hdr) {
        device->GetImmediateContext(&context);
        auto compile = [&](const char* entry, ID3D11ComputeShader** shader) {
            ComPtr<ID3DBlob> binary;
            return SUCCEEDED(D3DCompile(code, sizeof(code)-1, nullptr, nullptr, nullptr,
                entry, "cs_5_0", D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &binary, nullptr))
                && SUCCEEDED(device->CreateComputeShader(binary->GetBufferPointer(),
                    binary->GetBufferSize(), nullptr, shader));
        };
        if (!compile(hdr ? "packHDR" : "packSDR", &pack) ||
            (!hdr && !compile("detectHighlights", &detect))) return false;

        D3D11_TEXTURE2D_DESC desc = {};
        desc.Width = shape.w;
        desc.Height = shape.h;
        desc.ArraySize = desc.MipLevels = desc.SampleDesc.Count = 1;
        desc.Format = DXGI_FORMAT_R16G16B16A16_FLOAT;
        desc.BindFlags = D3D11_BIND_SHADER_RESOURCE;
        if (FAILED(device->CreateTexture2D(&desc, nullptr, &crop)) ||
            FAILED(device->CreateShaderResourceView(crop.Get(), nullptr, &input))) return false;
        D3D11_BUFFER_DESC buf = {};
        buf.ByteWidth = sizeof(shape);
        buf.BindFlags = D3D11_BIND_CONSTANT_BUFFER;
        buf.Usage = D3D11_USAGE_IMMUTABLE;
        D3D11_SUBRESOURCE_DATA data = {&shape, 0, 0};
        if (FAILED(device->CreateBuffer(&buf, &data, &layout))) return false;
        auto createOutput = [&](UINT length, ID3D11Buffer** storage, ID3D11UnorderedAccessView** view) {
            D3D11_BUFFER_DESC buffer = {};
            buffer.ByteWidth = length;
            buffer.BindFlags = D3D11_BIND_UNORDERED_ACCESS;
            D3D11_UNORDERED_ACCESS_VIEW_DESC uav = {};
            uav.Format = DXGI_FORMAT_R32_UINT;
            uav.ViewDimension = D3D11_UAV_DIMENSION_BUFFER;
            uav.Buffer.NumElements = length/4;
            return SUCCEEDED(device->CreateBuffer(&buffer, nullptr, storage))
                && SUCCEEDED(device->CreateUnorderedAccessView(*storage, &uav, view));
        };
        bytes = shape.width * shape.height * (hdr ? 3 : 4);
        if (!createOutput(bytes, &pixels, &output) ||
            (!hdr && !createOutput(4, &peak, &flag))) return false;
        const UINT tile = hdr ? 32 : 16;
        groupsX = (shape.width+tile-1)/tile;
        groupsY = (shape.height+tile-1)/tile;
        buf = {};
        buf.ByteWidth = bytes;
        buf.Usage = D3D11_USAGE_STAGING;
        buf.CPUAccessFlags = D3D11_CPU_ACCESS_READ;
        return SUCCEEDED(device->CreateBuffer(&buf, nullptr, &staging));
    }

    bool convert(ID3D11Texture2D* frame, const D3D11_BOX* area, void* dst, size_t length) {
        if (length != bytes) return false;
        context->CopySubresourceRegion(crop.Get(),0,0,0,0,frame,0,area);
        ID3D11UnorderedAccessView* views[] = {output.Get(),flag.Get()};
        context->CSSetShaderResources(0,1,input.GetAddressOf());
        context->CSSetConstantBuffers(0,1,layout.GetAddressOf());
        context->CSSetUnorderedAccessViews(0,2,views,nullptr);
        if (detect) {
            const UINT zero[4] = {};
            context->ClearUnorderedAccessViewUint(flag.Get(),zero);
            context->CSSetShader(detect.Get(),nullptr,0);
            context->Dispatch(groupsX,groupsY,1);
        }
        context->CSSetShader(pack.Get(),nullptr,0);
        context->Dispatch(groupsX,groupsY,1);
        ID3D11UnorderedAccessView* clear[2] = {};
        ID3D11ShaderResourceView* empty = nullptr;
        context->CSSetUnorderedAccessViews(0,2,clear,nullptr);
        context->CSSetShaderResources(0,1,&empty);
        context->CopyResource(staging.Get(), pixels.Get());
        D3D11_MAPPED_SUBRESOURCE mapped = {};
        if (FAILED(context->Map(staging.Get(),0,D3D11_MAP_READ,0,&mapped))) return false;
        std::memcpy(dst,mapped.pData,bytes);
        context->Unmap(staging.Get(),0);
        return true;
    }
};
}

extern "C" void* shunying_converter_open(ID3D11Device* device, UINT w, UINT h, UINT width,
                                          UINT height, float white, bool hdr) {
    std::unique_ptr<Converter> converter(new (std::nothrow) Converter());
    Layout shape = {w,h,width,height,white,{}};
    if (!converter || !converter->init(device,shape,hdr)) return nullptr;
    return converter.release();
}

extern "C" bool shunying_converter_read(void* converter, ID3D11Texture2D* frame,
                                        const D3D11_BOX* area, void* dst, size_t length) {
    return static_cast<Converter*>(converter)->convert(frame,area,dst,length);
}

extern "C" void shunying_converter_close(void* converter) {
    delete static_cast<Converter*>(converter);
}
