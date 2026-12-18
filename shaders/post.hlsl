struct V2P {
    float4 uv : TEXCOORD0;
};

//@vs
struct VsIn {
    float2 pos : POSITION;
    float2 uv : TEXCOORD0;
    float4 col : COLOR0;
};

void vs_main(VsIn i, out V2P o, out float4 pos : MN_POSITION) {
    o.uv = float4(i.uv, 0.0, 0.0);
    pos = float4(i.pos + vc[0].xy, 0.5, 1.0);
}

//@ps
float4 ps_main(V2P i) : MN_TARGET {
    return post_main(i.uv.xy);
}
