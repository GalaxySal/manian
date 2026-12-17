uniform sampler2DShadow u_shadow;

float shadowTap(vec3 c, vec2 o) {
    return texture(u_shadow, vec3(c.xy + o * u_shadow_info.xy, c.z));
}

float sunShadow(vec3 wp, vec3 n, float ndl) {
    if (u_shadow_params.z < 0.5) return 1.0;
    float vz = -(u_view * vec4(wp, 1.0)).z;
    if (vz >= u_shadow_params.y) return 1.0;
    int ci = vz < u_shadow_params.x ? 0 : 1;
    mat4 m = u_shadow_vp[ci];
    float invRadius = length(vec3(m[0][0], m[1][0], m[2][0]));
    float texel = 2.0 / max(invRadius * u_shadow_info.w, 1e-4);
    vec3 p = wp + n * texel * (0.9 + 1.6 * (1.0 - clamp(ndl, 0.0, 1.0)));
    vec4 sc = m * vec4(p, 1.0);
    vec3 c = sc.xyz / sc.w;
    c.xy = c.xy * 0.5 + 0.5;
    if (any(lessThan(c.xy, vec2(0.0))) || any(greaterThan(c.xy, vec2(1.0))) || c.z >= 1.0) return 1.0;
    float base = float(ci) * 0.5;
    c.x = clamp(base + c.x * 0.5, base + u_shadow_info.x * 2.0, base + 0.5 - u_shadow_info.x * 2.0);
    float s;
    if (u_shadow_info.z > 0.5) {
        s = 0.25 * (shadowTap(c, vec2(-1.0, -1.0)) + shadowTap(c, vec2(1.0, -1.0)) + shadowTap(c, vec2(-1.0, 1.0)) + shadowTap(c, vec2(1.0, 1.0)));
    } else {
        s = shadowTap(c, vec2(0.0));
    }
    return mix(s, 1.0, smoothstep(u_shadow_params.y * 0.8, u_shadow_params.y, vz));
}

float ggxD(float ndh, float a) {
    float a2 = a * a;
    float d = ndh * ndh * (a2 - 1.0) + 1.0;
    return a2 / (PI * d * d);
}

float smithV(float nov, float ndl, float a) {
    float a2 = a * a;
    float gv = ndl * sqrt(nov * nov * (1.0 - a2) + a2);
    float gl = nov * sqrt(ndl * ndl * (1.0 - a2) + a2);
    return 0.5 / max(gv + gl, 1e-5);
}

vec3 envBrdf(vec3 f0, float rough, float nov) {
    const vec4 c0 = vec4(-1.0, -0.0275, -0.572, 0.022);
    const vec4 c1 = vec4(1.0, 0.0425, 1.04, -0.04);
    vec4 r = rough * c0 + c1;
    float a004 = min(r.x * r.x, exp2(-9.28 * nov)) * r.x + r.y;
    vec2 ab = vec2(-1.04, 1.04) * a004 + r.zw;
    return f0 * ab.x + ab.y;
}

vec3 surfaceBrdf(vec3 n, vec3 v, vec3 l, vec3 diff, vec3 f0, float a, float cc, float nov) {
    float ndl = clamp(dot(n, l), 0.0, 1.0);
    if (ndl <= 0.0) return vec3(0.0);
    vec3 h = normalize(v + l);
    float ndh = clamp(dot(n, h), 0.0, 1.0);
    float fw = pow(1.0 - clamp(dot(v, h), 0.0, 1.0), 5.0);
    vec3 f = f0 + (1.0 - f0) * fw;
    vec3 col = (1.0 - f) * diff * (1.0 / PI) + ggxD(ndh, a) * smithV(nov, ndl, a) * f;
    if (cc > 0.0) {
        float fc = (0.04 + 0.96 * fw) * cc;
        const float ac = 0.06 * 0.06;
        col = col * (1.0 - fc) + vec3(ggxD(ndh, ac) * smithV(nov, ndl, ac) * fc);
    }
    return col * ndl;
}

vec3 shadeSurface(vec3 wp, vec3 n, vec3 albedo, float rough, float metal, float ao, float cc) {
    vec3 v = normalize(u_camera_pos.xyz - wp);
    float nov = clamp(dot(n, v), 1e-4, 1.0);
    rough = clamp(rough, 0.045, 1.0);
    float a = rough * rough;
    vec3 f0 = mix(vec3(0.04), albedo, metal);
    vec3 diff = albedo * (1.0 - metal);
    vec3 col = vec3(0.0);
    if (u_sun_dir.w > 0.0) {
        float ndl = dot(n, u_sun_dir.xyz);
        if (ndl > 0.0) {
            col += surfaceBrdf(n, v, u_sun_dir.xyz, diff, f0, a, cc, nov) * u_sun_color.rgb * u_sun_dir.w * sunShadow(wp, n, ndl);
        }
    }
    uint count = min(u_light_count.x, 16u);
    for (uint i = 0u; i < count; i++) {
        vec4 pr = u_lights[i * 2u];
        vec3 d = pr.xyz - wp;
        float d2 = dot(d, d);
        float r2 = pr.w * pr.w;
        if (d2 >= r2 || d2 < 1e-8) continue;
        float fall = 1.0 - d2 / r2;
        col += surfaceBrdf(n, v, d * inversesqrt(d2), diff, f0, a, cc, nov) * u_lights[i * 2u + 1u].rgb * (fall * fall);
    }
    vec3 r = reflect(-v, n);
    vec3 env = mix(skyBase(r), hemiAmbient(r), rough);
    col += hemiAmbient(n) * diff * ao + env * envBrdf(f0, rough, nov) * ao;
    if (cc > 0.0) {
        float fc = (0.04 + 0.96 * pow(1.0 - nov, 5.0)) * cc;
        col = col * (1.0 - fc) + skyBase(r) * fc * ao;
    }
    return col;
}
