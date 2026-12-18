#define float2 vec2
#define float3 vec3
#define float4 vec4
#define int2 ivec2
#define int3 ivec3
#define int4 ivec4
#define lerp mix
#define frac fract
#define rsqrt inversesqrt
#define atan2 atan
#define ddx dFdx
#define ddy dFdy
#define saturate(x) clamp((x), 0.0, 1.0)
#define MN_CONST const
#define MN_GLSL 1
#ifdef MN_VS
uniform vec4 vc[224];
uniform float mn_flip_y;
#define MN_OUT_POS(p) gl_Position = vec4((p).x, (p).y * mn_flip_y, (p).z * 2.0 - (p).w, (p).w)
#define XFORM4(b, v) vec4(dot(vc[(b)], (v)), dot(vc[(b) + 1], (v)), dot(vc[(b) + 2], (v)), dot(vc[(b) + 3], (v)))
#define XFORM3(b, v) vec3(dot(vc[(b)], (v)), dot(vc[(b) + 1], (v)), dot(vc[(b) + 2], (v)))
#endif
#ifdef MN_PS
uniform vec4 pc[64];
layout(location = 0) out vec4 mn_target;
#endif
uniform sampler2D mn_tex[8];
#define DECL_TEX(n)
#define TEX(n, uv) texture(mn_tex[n], (uv))
#define TEXLOD(n, uv, l) textureLod(mn_tex[n], (uv), (l))
#define UNPACK_N(n) ((n).xyz * 2.0 - 1.0)
