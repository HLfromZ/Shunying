// SPDX-License-Identifier: Apache-2.0
// Modified for Shunying since the 0.3.9 reference. See docs/lineage.json and NOTICE.txt.
#include <metal_stdlib>
using namespace metal;

float3 pqRGB(texture2d<half,access::read> image, uint2 p, device const float *table) {
    // Table addresses use the exact bit patterns of ScreenCaptureKit's FP16 samples.
    const ushort4 rgb=as_type<ushort4>(image.read(min(p,uint2(image.get_width()-1,image.get_height()-1))));
    return saturate(float3(table[rgb.r],table[rgb.g],table[rgb.b]));
}

kernel void packHDR(texture2d<half,access::read> image [[texture(0)]],
                    device ushort *out [[buffer(0)]],
                    device const float *table [[buffer(1)]],
                    constant uint2 &size [[buffer(2)]],
                    uint2 group [[thread_position_in_grid]]) {
    uint2 p=group*2;
    float3 a=pqRGB(image,p,table);
    float3 b=pqRGB(image,p+uint2(1,0),table);
    float3 c=pqRGB(image,p+uint2(0,1),table);
    float3 d=pqRGB(image,p+uint2(1,1),table);
    const float3 weights=float3(0.2627,0.678,0.0593);
    float4 y=float4(dot(a,weights),dot(b,weights),dot(c,weights),dot(d,weights));
    ushort4 luma=ushort4(64.5f+876.0f*y)<<6;
    uint at=p.y*size.x+p.x;
    out[at]=luma.x;out[at+1]=luma.y;
    out[at+size.x]=luma.z;out[at+size.x+1]=luma.w;
    float2 diff=(a+b+c+d).br-(y.x+y.y+y.z+y.w);
    ushort2 chroma=ushort2(clamp(512.5f+diff*112.0f/(1.0f-weights.br),64.0f,960.0f))<<6;
    uint uv=size.x*size.y+group.y*size.x+p.x;
    out[uv]=chroma.x;out[uv+1]=chroma.y;
}

kernel void packSDR(texture2d<half,access::read> image [[texture(0)]],
                    device uchar4 *out [[buffer(0)]],
                    constant uint2 &size [[buffer(2)]],
                    uint2 p [[thread_position_in_grid]]) {
    float3 v=float3(image.read(min(p,uint2(image.get_width()-1,image.get_height()-1))).rgb);
    float3 linear=saturate(float3(dot(v,float3(1.660491,-0.5876411,-0.07284986)),
                                  dot(v,float3(-0.12455048,1.1328999,-0.00834942)),
                                  dot(v,float3(-0.01815076,-0.1005789,1.1187297))));
    float3 s=select(12.92f*linear,1.055f*pow(linear,float3(1.0/2.4))-0.055f,linear>0.0031308f);
    out[p.y*size.x+p.x]=uchar4(uchar3(255.0f*s+0.5f),255);
}

