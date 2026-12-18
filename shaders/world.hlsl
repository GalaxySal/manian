struct V2P {
    float4 col : COLOR0;
    float4 lp : TEXCOORD0;
    float4 nrm : TEXCOORD1;
    float4 uv : TEXCOORD2;
    float4 mat : TEXCOORD3;
    float4 sh0 : TEXCOORD4;
    float4 sh1 : TEXCOORD5;
};

//@vs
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

void vs_main(VsIn i, out V2P o, out float4 pos : MN_POSITION) {
    float4 p = float4(i.pos, 1.0);
    float3 n = UNPACK_N(i.nrm);
    float3 wp;
    float3 wn;
    float4 col = i.col * vc[27];
#ifdef V_INST
    wp = float3(dot(i.r0, p), dot(i.r1, p), dot(i.r2, p)) - vc[7].xyz;
    wn = float3(dot(i.r0.xyz, n), dot(i.r1.xyz, n), dot(i.r2.xyz, n));
    col *= i.tint;
#elif defined(V_SKIN)
    int b0 = (int)(i.bones.x * 255.0 + 0.5) * 3 + 30;
    int b1 = (int)(i.bones.y * 255.0 + 0.5) * 3 + 30;
    int b2 = (int)(i.bones.z * 255.0 + 0.5) * 3 + 30;
    int b3 = (int)(i.bones.w * 255.0 + 0.5) * 3 + 30;
    float4 w = i.weights / max(dot(i.weights, float4(1.0, 1.0, 1.0, 1.0)), 0.001);
    wp = XFORM3(b0, p) * w.x + XFORM3(b1, p) * w.y + XFORM3(b2, p) * w.z + XFORM3(b3, p) * w.w;
    float4 n4 = float4(n, 0.0);
    wn = XFORM3(b0, n4) * w.x + XFORM3(b1, n4) * w.y + XFORM3(b2, n4) * w.z + XFORM3(b3, n4) * w.w;
#else
    wp = XFORM3(4, p);
    wn = XFORM3(4, float4(n, 0.0));
#endif
    float cls = floor(i.mat.w * 255.0 + 0.5);
    float sway = step(abs(cls - 13.0), 0.5) * vc[14].y * max(i.pos.y, 0.0);
    float ph = vc[7].w * 1.7 + (wp.x + vc[7].x) * 0.21 + (wp.z + vc[7].z) * 0.17;
    wp.xz += float2(sin(ph), cos(ph * 1.3)) * sway * 0.03;
    float gate = 1.0;
    if (abs(cls - 20.0) < 0.5) {
        gate = vc[15 + (int)(clamp(i.uv.x, 0.0, 11.0) + 0.5)].x;
    }
    pos = XFORM4(0, float4(wp, 1.0));
    pos.z -= vc[14].x * pos.w;
    o.col = col;
    o.lp = float4(wp, gate);
    o.nrm = float4(wn, i.nrm.w);
    o.uv = float4(i.uv, vc[14].z, pos.z / pos.w);
    o.mat = float4(i.mat.xyz, cls);
    float3 sn = normalize(wn);
    o.sh0 = float4(XFORM3(8, float4(wp + sn * vc[28].x, 1.0)), 0.0);
    o.sh1 = float4(XFORM3(11, float4(wp + sn * vc[28].y, 1.0)), 0.0);
}

//@ps
float4 ps_main(V2P i) : MN_TARGET {
#ifdef W_SHADOW
#ifdef W_ALPHATEST
    float4 an = TEX(0, i.uv.xy * 1.5);
    float2 rc = i.uv.xy * 2.0 - 1.0;
    ALPHA_CLIP(i.col.a * (an.a * 1.25 + 0.35 - dot(rc, rc) * 0.55));
#endif
    return float4(i.uv.w, i.uv.w, i.uv.w, 1.0);
#elif defined(W_SPRITE)
    float2 rc = i.uv.xy * 2.0 - 1.0;
    float fall = saturate(1.0 - dot(rc, rc));
    fall *= fall;
    float fog = fog_amount(i.lp.xyz, cam_local());
    float3 glow = i.col.rgb * i.mat.z * 16.0 * fall * fall * (1.0 - fog);
    return float4(glow * pc[6].w, i.col.a * fall);
#elif defined(W_WATER)
    float3 cam = cam_local();
    float3 v = normalize(cam - i.lp.xyz);
    float t = pc[1].w;
    float2 wuv = i.lp.xz;
    float4 w0 = TEX(0, wuv * 0.03125 + float2(t * 0.004, t * 0.003));
    float4 w1 = TEX(0, wuv * 0.125 - float2(t * 0.011, -t * 0.007));
    float2 slope = (w0.rg - 0.5) * 0.35 + (w1.gb - 0.5) * 0.25;
    float3 n = normalize(float3(slope.x, 1.0, slope.y));
    float nv = saturate(dot(n, v));
    float fres = 0.02 + 0.98 * pow(1.0 - nv, 5.0);
    float3 r = reflect(-v, n);
    float3 sky = sky_base(float3(r.x, abs(r.y), r.z));
    float3 deep = pc[25].rgb;
    float3 shallow = pc[24].rgb * (i.col.rgb * i.col.rgb);
    float depthk = saturate(i.col.a);
    float3 body = lerp(shallow, deep, depthk) * (pc[2].rgb + pc[1].rgb * saturate(dot(n, sun_dir())) * 0.4);
    float3 h = normalize(sun_dir() + v);
    float vis = shadow_at(i.sh0.xyz, i.sh1.xyz);
    float glint = pow(saturate(dot(n, h)), 600.0) * 60.0 * vis;
    float3 c = lerp(body, sky, fres) + pc[1].rgb * glint;
    float foam = smoothstep(0.25, 0.0, depthk) * smoothstep(0.45, 0.7, w1.r);
    c = lerp(c, (pc[2].rgb + pc[1].rgb) * 0.8, foam);
    c += point_lights(i.lp.xyz, n, 0.0) * 0.15;
    c = fog_apply(c, i.lp.xyz, cam);
    float a = saturate(depthk * 4.0 + foam + fres);
    return float4(c * pc[6].w, a);
#else
    Surf s;
    s.albedo = i.col.rgb * i.col.rgb;
    s.n = normalize(i.nrm.xyz);
    s.ao = i.nrm.w;
    s.rough = i.mat.x;
    s.metal = i.mat.y;
    s.emis = i.mat.z * i.lp.w;
    s.cls = i.mat.w;
    s.wrap = 0.0;
    s.coat = 0.0;
#ifdef W_ALPHATEST
    float4 an = TEX(0, i.uv.xy * 1.5);
    float2 rc = i.uv.xy * 2.0 - 1.0;
    ALPHA_CLIP(i.col.a * (an.a * 1.25 + 0.35 - dot(rc, rc) * 0.55));
#endif
    surface_detail(s, i.lp.xyz, i.uv.xy, i.uv.z);
    float3 c = shade(s, i.lp.xyz, i.sh0.xyz, i.sh1.xyz);
    c = fog_apply(c, i.lp.xyz, cam_local());
    return float4(c * pc[6].w, i.col.a);
#endif
}
