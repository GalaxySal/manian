struct V2P {
    float4 col : COLOR0;
    float4 uv : TEXCOORD0;
};

//@vs
struct VsIn {
    float2 pos : POSITION;
    float2 uv : TEXCOORD0;
    float4 col : COLOR0;
};

void vs_main(VsIn i, out V2P o, out float4 pos : MN_POSITION) {
    o.col = i.col;
    o.uv = float4(i.uv, 0.0, 0.0);
    pos = XFORM4(0, float4(i.pos, 0.0, 1.0));
}

//@ps
DECL_TEX(0)

float4 ps_main(V2P i) : MN_TARGET {
    float4 t = TEX(0, i.uv.xy);
#ifdef U_RGBA
    return i.col * t;
#else
    return float4(i.col.rgb, i.col.a * t.r);
#endif
}
