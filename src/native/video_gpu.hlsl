R"shader(
// SPDX-License-Identifier: Apache-2.0
// Modified for Shunying since the 0.3.9 reference. See docs/lineage.json and NOTICE.txt.
// The capture texture holds linear scRGB. Restrict all reads to the selection.
Texture2D<float4> source : register(t0);
RWBuffer<uint> outputWords : register(u0);
RWBuffer<uint> highlights : register(u1);

cbuffer Dimensions : register(b0) {
    uint2 size;
    uint2 padded;
    float white;
};

float3 pixel(uint2 p) {
    return source.Load(int3(min(p, size - 1), 0)).rgb * white;
}

float3 pq(float3 rgb) {
    float3 rec2020 = mul(float3x3(
        0.6274039,  0.3292830,  0.04331307,
        0.06909729, 0.9195404,  0.01136232,
        0.01639144, 0.08801331, 0.89559525), rgb);
    float3 v = pow(saturate(rec2020 * (203.0 / 10000.0)), 2610.0 / 16384.0);
    return pow((3424.0/4096.0 + v * (2413.0/128.0)) / (1.0 + v * (2392.0/128.0)), 2523.0/32.0);
}

uint pair10(float a, float b) {
    return ((uint)(a + 0.5) << 6) | ((uint)(b + 0.5) << 22);
}

[numthreads(16,16,1)]
void packHDR(uint3 tid : SV_DispatchThreadID) {
    uint2 p = tid.xy * 2;
    if (any(p >= padded)) return;
    float3 a = pq(pixel(p)), b = pq(pixel(p + uint2(1,0)));
    float3 c = pq(pixel(p + uint2(0,1))), d = pq(pixel(p + uint2(1,1)));
    const float3 coeff = float3(0.2627, 0.6780, 0.0593);
    float4 y = float4(dot(a,coeff), dot(b,coeff), dot(c,coeff), dot(d,coeff));
    float4 luma = 64.0 + y * 876.0;
    uint index = p.y * (padded.x/2) + tid.x;
    outputWords[index] = pair10(luma.x, luma.y);
    outputWords[index + padded.x/2] = pair10(luma.z, luma.w);
    float2 uv = (a+b+c+d).br - (y.x+y.y+y.z+y.w);
    uv = clamp(512.0 + uv * 112.0 / (1.0 - coeff.br), 64.0, 960.0);
    outputWords[padded.x*padded.y/2 + tid.y*(padded.x/2) + tid.x] = pair10(uv.x, uv.y);
}

[numthreads(16,16,1)]
void detectHighlights(uint3 tid : SV_DispatchThreadID) {
    if (any(tid.xy >= size)) return;
    if (any(pixel(tid.xy) > 1.01)) InterlockedOr(highlights[0], 1);
}

float srgb(float x) {
    return x <= 0.0031308 ? 12.92*x : 1.055*pow(x,1.0/2.4)-0.055;
}

[numthreads(16,16,1)]
void packSDR(uint3 tid : SV_DispatchThreadID) {
    if (any(tid.xy >= padded)) return;
    float3 rgb = max(0.0, pixel(tid.xy));
    float peak = max(rgb.r, max(rgb.g, rgb.b));
    if (highlights[0] != 0 && peak > 0.5) rgb *= (1.0 - 0.25/peak)/peak;
    uint3 s = (uint3)(255.0 * saturate(float3(srgb(rgb.r),srgb(rgb.g),srgb(rgb.b))) + 0.5);
    outputWords[tid.y*padded.x+tid.x] = 0xff000000 | (s.z<<16) | (s.y<<8) | s.x;
}
)shader"
