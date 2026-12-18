#ifdef MN_SM4
#define MN_POSITION SV_Position
#define MN_TARGET SV_Target0
#define DECL_TEX(n) Texture2D t##n : register(t##n); SamplerState s##n : register(s##n);
#define TEX(n, uv) t##n.Sample(s##n, (uv))
#define TEXLOD(n, uv, l) t##n.SampleLevel(s##n, (uv), (l))
#ifdef MN_VS
cbuffer MnVs : register(b0) { float4 vc[224]; };
#endif
#ifdef MN_PS
cbuffer MnPs : register(b1) { float4 pc[64]; };
#endif
#else
#define MN_POSITION POSITION
#define MN_TARGET COLOR0
#define DECL_TEX(n) sampler2D t##n : register(s##n);
#define TEX(n, uv) tex2D(t##n, (uv))
#define TEXLOD(n, uv, l) tex2Dlod(t##n, float4((uv), 0.0, (l)))
#ifdef MN_VS
float4 vc[224] : register(c0);
#endif
#ifdef MN_PS
float4 pc[64] : register(c0);
#endif
#endif
#define MN_CONST static const
#define MN_HLSL 1
#define XFORM4(b, v) float4(dot(vc[(b)], (v)), dot(vc[(b) + 1], (v)), dot(vc[(b) + 2], (v)), dot(vc[(b) + 3], (v)))
#define XFORM3(b, v) float3(dot(vc[(b)], (v)), dot(vc[(b) + 1], (v)), dot(vc[(b) + 2], (v)))
#define UNPACK_N(n) ((n).xyz * 2.0 - 1.0)
