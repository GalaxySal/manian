in vec2 v_uv;
layout(location = 0) out vec4 o_color;

uniform sampler2D u_src;
uniform sampler2D u_bloom;
uniform vec4 u_texel;

#ifdef BRIGHT
void main() {
    vec2 o = u_texel.xy;
    vec3 c = texture(u_src, v_uv + vec2(-o.x, -o.y)).rgb + texture(u_src, v_uv + vec2(o.x, -o.y)).rgb
           + texture(u_src, v_uv + vec2(-o.x, o.y)).rgb + texture(u_src, v_uv + vec2(o.x, o.y)).rgb;
    c *= 0.25 * u_sun_color.w;
    c = min(c, vec3(64.0));
    float l = max(c.r, max(c.g, c.b));
    float k = max(l - 1.0, 0.0) / max(l, 1e-4);
    o_color = vec4(c * k, 1.0);
}
#endif

#ifdef BLUR
void main() {
    vec2 d = u_texel.xy * u_texel.zw;
    vec3 c = texture(u_src, v_uv).rgb * 0.227027;
    c += (texture(u_src, v_uv + d * 1.384615).rgb + texture(u_src, v_uv - d * 1.384615).rgb) * 0.316216;
    c += (texture(u_src, v_uv + d * 3.230769).rgb + texture(u_src, v_uv - d * 3.230769).rgb) * 0.070270;
    o_color = vec4(c, 1.0);
}
#endif

#ifdef TONEMAP
vec3 aces(vec3 x) {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}

void main() {
    vec3 c = texture(u_src, v_uv).rgb * u_sun_color.w;
#ifdef BLOOM
    c += texture(u_bloom, v_uv).rgb * 0.6;
#endif
    c = pow(aces(c), vec3(1.0 / 2.2));
    c += (hash12(gl_FragCoord.xy) - 0.5) * (1.0 / 255.0);
    o_color = vec4(c, dot(c, vec3(0.299, 0.587, 0.114)));
}
#endif

#ifdef FXAA
void main() {
    vec2 rcp = u_texel.xy;
    float lM = texture(u_src, v_uv).a;
    float lNW = texture(u_src, v_uv + vec2(-1.0, -1.0) * rcp).a;
    float lNE = texture(u_src, v_uv + vec2(1.0, -1.0) * rcp).a;
    float lSW = texture(u_src, v_uv + vec2(-1.0, 1.0) * rcp).a;
    float lSE = texture(u_src, v_uv + vec2(1.0, 1.0) * rcp).a;
    float lMin = min(lM, min(min(lNW, lNE), min(lSW, lSE)));
    float lMax = max(lM, max(max(lNW, lNE), max(lSW, lSE)));
    if (lMax - lMin < max(0.0312, lMax * 0.125)) {
        o_color = vec4(texture(u_src, v_uv).rgb, 1.0);
        return;
    }
    vec2 dir = vec2(-((lNW + lNE) - (lSW + lSE)), (lNW + lSW) - (lNE + lSE));
    float reduce = max((lNW + lNE + lSW + lSE) * 0.25 * 0.125, 1.0 / 128.0);
    float scale = 1.0 / (min(abs(dir.x), abs(dir.y)) + reduce);
    dir = clamp(dir * scale, vec2(-8.0), vec2(8.0)) * rcp;
    vec3 a = 0.5 * (texture(u_src, v_uv + dir * (1.0 / 3.0 - 0.5)).rgb + texture(u_src, v_uv + dir * (2.0 / 3.0 - 0.5)).rgb);
    vec3 b = a * 0.5 + 0.25 * (texture(u_src, v_uv - dir * 0.5).rgb + texture(u_src, v_uv + dir * 0.5).rgb);
    float lB = dot(b, vec3(0.299, 0.587, 0.114));
    o_color = vec4((lB < lMin || lB > lMax) ? a : b, 1.0);
}
#endif

