struct V2P {
    float4 ray : TEXCOORD0;
};

//@vs
struct VsIn {
    float2 pos : POSITION;
    float2 uv : TEXCOORD0;
    float4 col : COLOR0;
};

void vs_main(VsIn i, out V2P o, out float4 pos : MN_POSITION) {
    float3 top = lerp(vc[1].xyz, vc[2].xyz, i.uv.x);
    float3 bot = lerp(vc[3].xyz, vc[4].xyz, i.uv.x);
    o.ray = float4(lerp(top, bot, i.uv.y), 0.0);
    pos = float4(i.pos + vc[0].xy, 1.0, 1.0);
}

//@ps
float4 ps_main(V2P i) : MN_TARGET {
    return float4(sky_full(normalize(i.ray.xyz)) * pc[6].w, 1.0);
}
