struct V2P {
    float4 color : COLOR0;
    float2 uv : TEXCOORD0;
    float3 nrm : TEXCOORD1;
};

//@vs
#if defined(V_UI) || defined(V_POST) || defined(V_SOLID)
struct VsIn {
    float2 pos : POSITION;
    float2 uv : TEXCOORD0;
    float4 col : COLOR0;
};
#else
struct VsIn {
    float3 pos : POSITION;
    float4 nrm : NORMAL;
    float2 uv : TEXCOORD0;
    float4 col : COLOR0;
    float4 mat : TEXCOORD1;
#ifdef V_INST
    float4 r0 : TEXCOORD4;
    float4 r1 : TEXCOORD5;
    float4 r2 : TEXCOORD6;
    float4 tint : TEXCOORD7;
#endif
#ifdef V_SKIN
    float4 bones : BLENDINDICES;
    float4 weights : BLENDWEIGHT;
#endif
};
#endif

void vs_main(VsIn i, out V2P o, out float4 pos : MN_POSITION) {
#if defined(V_UI) || defined(V_POST) || defined(V_SOLID)
    pos = XFORM4(0, float4(i.pos, 0.0, 1.0));
    o.color = i.col;
    o.uv = i.uv;
    o.nrm = float3(0.0, 0.0, 1.0);
#else
    float4 p = float4(i.pos, 1.0);
    float3 n = UNPACK_N(i.nrm);
    float3 wp;
    float3 wn;
#ifdef V_INST
    wp = float3(dot(i.r0, p), dot(i.r1, p), dot(i.r2, p));
    wn = float3(dot(i.r0.xyz, n), dot(i.r1.xyz, n), dot(i.r2.xyz, n));
    o.color = i.tint;
#elif defined(V_SKIN)
    int b0 = (int)(i.bones.x * 255.0 + 0.5) * 3 + 8;
    int b1 = (int)(i.bones.y * 255.0 + 0.5) * 3 + 8;
    float3 p0 = XFORM3(b0, p);
    float3 p1 = XFORM3(b1, p);
    float3 n0 = XFORM3(b0, float4(n, 0.0));
    float3 n1 = XFORM3(b1, float4(n, 0.0));
    wp = p0 * i.weights.x + p1 * i.weights.y;
    wn = n0 * i.weights.x + n1 * i.weights.y;
    o.color = i.col;
#else
    wp = XFORM3(4, p);
    wn = XFORM3(4, float4(n, 0.0));
    o.color = i.col;
#endif
    pos = XFORM4(0, float4(wp, 1.0));
    o.uv = i.uv;
    o.nrm = wn;
#endif
}

//@ps
DECL_TEX(0)

float4 ps_main(V2P i) : MN_TARGET {
#ifdef V_SOLID
    return i.color;
#elif defined(V_UI)
    return float4(i.color.rgb, i.color.a * TEX(0, i.uv).r);
#elif defined(V_POST)
    float3 c = TEX(0, i.uv).rgb;
    return float4(saturate(c), 1.0);
#else
    float3 n = normalize(i.nrm);
    float d = saturate(dot(n, pc[0].xyz)) * 0.8 + 0.2;
    float3 albedo = i.color.rgb;
#ifdef V_LIT
    albedo *= TEX(0, i.uv).rgb;
#endif
    return float4(albedo * d * pc[1].x, 1.0);
#endif
}
