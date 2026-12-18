#ifdef MN_PS

float3 box4(float2 uv) {
    float2 o = pc[0].xy;
    float3 a = TEX(0, uv + float2(-o.x, -o.y)).rgb;
    float3 b = TEX(0, uv + float2(o.x, -o.y)).rgb;
    float3 c = TEX(0, uv + float2(-o.x, o.y)).rgb;
    float3 d = TEX(0, uv + float2(o.x, o.y)).rgb;
    return (a + b + c + d) * 0.25;
}

float3 aces(float3 x) {
    return saturate((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14));
}

float lum3(float3 c) {
    return dot(c, float3(0.2126, 0.7152, 0.0722));
}

float4 post_main(float2 uv) {
#ifdef P_BRIGHT
    float3 c = box4(uv) * pc[0].w * pc[1].x;
    float l = lum3(c);
    return float4(c * (max(l - pc[0].z, 0.0) / max(l, 0.0001)), 1.0);
#elif defined(P_DOWN)
    return float4(box4(uv), 1.0);
#elif defined(P_UP)
    return float4(box4(uv) * pc[0].z, 1.0);
#elif defined(P_FXAA)
    float2 o = pc[0].xy;
    float3 m = TEX(0, uv).rgb;
    float lm = lum3(m);
    float ln = lum3(TEX(0, uv + float2(0.0, -o.y)).rgb);
    float ls = lum3(TEX(0, uv + float2(0.0, o.y)).rgb);
    float lw = lum3(TEX(0, uv + float2(-o.x, 0.0)).rgb);
    float le = lum3(TEX(0, uv + float2(o.x, 0.0)).rgb);
    float lo = min(lm, min(min(ln, ls), min(lw, le)));
    float hi = max(lm, max(max(ln, ls), max(lw, le)));
    float range = hi - lo;
    float3 res = m;
    if (range > max(0.05, hi * 0.15)) {
        float2 dir = float2(ls - ln, lw - le);
        float k = 1.0 / (min(abs(dir.x), abs(dir.y)) + 0.0625 * range + 0.001);
        dir = clamp(dir * k, -2.0, 2.0) * o;
        float3 a = (TEXLOD(0, uv - dir * 0.1667, 0.0).rgb + TEXLOD(0, uv + dir * 0.1667, 0.0).rgb) * 0.5;
        float3 b = a * 0.5 + (TEXLOD(0, uv - dir * 0.5, 0.0).rgb + TEXLOD(0, uv + dir * 0.5, 0.0).rgb) * 0.25;
        float lb = lum3(b);
        res = (lb < lo || lb > hi) ? a : b;
    }
    return float4(res, 1.0);
#else
    float3 c = TEX(0, uv).rgb * pc[0].w;
#ifdef P_BLOOM
    c += TEX(1, uv).rgb * pc[0].z;
#endif
    c *= pc[1].x;
    c = aces(c);
    c = pow(max(c, F3(0.0)), F3(1.0 / 2.2));
    float l = lum3(c);
    c = lerp(F3(l), c, pc[1].z);
    c = (c - 0.5) * pc[1].y + 0.5;
    c = c * pc[3].rgb + pc[2].rgb * (1.0 - c);
    float2 q = uv * 2.0 - 1.0;
    c *= 1.0 - dot(q, q) * pc[1].w;
    return float4(saturate(c), 1.0);
#endif
}
#endif
