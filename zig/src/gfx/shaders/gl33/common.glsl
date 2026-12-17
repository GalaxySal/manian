layout(std140) uniform Frame {
    mat4 u_view;
    mat4 u_proj;
    mat4 u_view_proj;
    mat4 u_inv_view_proj;
    mat4 u_shadow_vp[2];
    vec4 u_camera_pos;
    vec4 u_sun_dir;
    vec4 u_sun_color;
    vec4 u_sky_zenith;
    vec4 u_sky_horizon;
    vec4 u_ambient_ground;
    vec4 u_fog;
    vec4 u_fog_params;
    vec4 u_weather;
    vec4 u_shadow_params;
    vec4 u_screen;
    vec4 u_misc;
    uvec4 u_light_count;
    vec4 u_lights[32];
    vec4 u_shadow_info;
};

const float PI = 3.14159265;

vec3 toLinear(vec3 c) {
    return pow(max(c, vec3(0.0)), vec3(2.2));
}

float hash12(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

float hash13(vec3 p) {
    p = fract(p * 0.1031);
    p += dot(p, p.zyx + 31.32);
    return fract((p.x + p.y) * p.z);
}

float valueNoise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    float a = hash12(i);
    float b = hash12(i + vec2(1.0, 0.0));
    float c = hash12(i + vec2(0.0, 1.0));
    float d = hash12(i + vec2(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

const mat2 FBM_ROT = mat2(0.8, 0.6, -0.6, 0.8);

float fbm3(vec2 p) {
    float s = 0.5 * valueNoise(p);
    p = FBM_ROT * p * 2.03 + vec2(17.1, 9.4);
    s += 0.25 * valueNoise(p);
    p = FBM_ROT * p * 2.03 + vec2(17.1, 9.4);
    return (s + 0.125 * valueNoise(p)) / 0.875;
}

vec2 fbm5(vec2 p) {
    float s = 0.0;
    float a = 0.5;
    float low = 0.0;
    for (int i = 0; i < 5; i++) {
        s += a * valueNoise(p);
        if (i == 2) low = s / 0.875;
        p = FBM_ROT * p * 2.03 + vec2(17.1, 9.4);
        a *= 0.5;
    }
    return vec2(s / 0.96875, low);
}

vec3 hemiAmbient(vec3 n) {
    vec3 up = mix(u_sky_horizon.rgb, u_sky_zenith.rgb, clamp(n.y, 0.0, 1.0));
    return mix(u_ambient_ground.rgb, up, clamp(n.y * 0.5 + 0.5, 0.0, 1.0));
}

vec3 skyBase(vec3 rd) {
    float y = rd.y;
    vec3 col = mix(u_sky_horizon.rgb, u_sky_zenith.rgb, pow(clamp(y, 0.0, 1.0), 0.6));
    vec3 ground = u_ambient_ground.rgb * 0.35;
    col = mix(col, ground, smoothstep(0.0, -0.06, y));
    float fogAmt = clamp(u_fog.w * 2500.0, 0.0, 1.0);
    col = mix(col, u_fog.rgb, exp(-abs(y) * 9.0) * fogAmt * 0.85);
    return col;
}

vec3 sunScatter(vec3 rd) {
    float mu = clamp(dot(rd, u_sun_dir.xyz), -1.0, 1.0);
    float g = 0.76;
    float hg = (1.0 - g * g) / (4.0 * PI * pow(1.0 + g * g - 2.0 * g * mu, 1.5));
    vec3 sun = u_sun_color.rgb * u_sun_dir.w;
    return sun * (hg * 0.05 + pow(max(mu, 0.0), 6.0) * 0.04);
}

vec3 skyColor(vec3 rd) {
    vec3 col = skyBase(rd) + sunScatter(rd) * smoothstep(-0.1, 0.05, rd.y);
    float mu = dot(rd, u_sun_dir.xyz);
    vec3 sun = u_sun_color.rgb * u_sun_dir.w;
    float disk = smoothstep(0.99955, 0.99975, mu) * smoothstep(-0.01, 0.01, rd.y);
    float night = u_sky_horizon.w;
    float density = 0.0;
    vec3 cloudCol = vec3(0.0);
    if (rd.y > 0.0) {
        float wind = 0.3 + u_weather.w;
        vec2 uv = rd.xz / (rd.y + 0.12) * 1.3 + vec2(1.0, 0.35) * u_camera_pos.w * 0.006 * wind;
        vec2 nn = fbm5(uv * 1.7);
        float n = nn.x;
        float cover = clamp(u_sky_zenith.w, 0.0, 1.0);
        density = smoothstep(0.62 - cover * 0.5, 0.9 - cover * 0.38, n) * smoothstep(0.0, 0.18, rd.y);
        float n2 = fbm3(uv * 1.7 + u_sun_dir.xz * 0.08);
        float lit = clamp(0.55 + (nn.y - n2) * 4.0, 0.15, 1.0);
        vec3 amb = mix(u_sky_horizon.rgb, u_sky_zenith.rgb, 0.4) * 0.95;
        cloudCol = amb * mix(1.0, 0.6, density) + sun * lit * (0.18 + 0.5 * pow(max(mu, 0.0), 4.0));
        if (night > 0.01) {
            vec3 sp = rd * 260.0;
            float h = hash13(floor(sp));
            float star = step(0.9965, h) * smoothstep(0.42, 0.05, length(fract(sp) - 0.5));
            float tw = 0.6 + 0.4 * sin(u_camera_pos.w * (2.0 + h * 5.0) + h * 40.0);
            col += vec3(0.9, 0.93, 1.0) * star * tw * night * 3.0 * smoothstep(0.02, 0.2, rd.y) * (1.0 - density);
        }
    }
    col += sun * disk * 30.0 * (1.0 - density);
    col = mix(col, cloudCol, density * 0.92);
    return col;
}

float fogFactor(vec3 wp) {
    vec3 ro = u_camera_pos.xyz;
    vec3 d = wp - ro;
    float dist = length(d);
    float t = max(dist - u_fog_params.y, 0.0);
    if (t <= 0.0 || u_fog.w <= 0.0) return 0.0;
    float b = max(u_fog_params.x, 1e-6);
    float rdy = d.y / max(dist, 1e-4);
    float fy = b * rdy * t;
    float integ = abs(fy) > 1e-4 ? (1.0 - exp(-fy)) / fy : 1.0;
    float amount = u_fog.w * exp(-b * max(ro.y, -50.0)) * t * integ;
    return clamp(1.0 - exp(-amount), 0.0, 1.0);
}

vec3 fogTint(vec3 rd) {
    float s = pow(max(dot(rd, u_sun_dir.xyz), 0.0), 8.0);
    return mix(u_fog.rgb, u_sun_color.rgb * max(u_sun_dir.w, 0.0) * 0.35, s * 0.5);
}

vec3 applyFog(vec3 col, vec3 wp) {
    float f = fogFactor(wp);
    if (f <= 0.0) return col;
    vec3 rd = normalize(wp - u_camera_pos.xyz);
    return mix(col, fogTint(rd), f);
}
