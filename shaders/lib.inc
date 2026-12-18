#define F3(x) float3((x), (x), (x))
#ifdef MN_GLSL
#define ALPHA_CLIP(a) if ((a) < 0.5) discard
#define BRANCH
#else
#define ALPHA_CLIP(a) clip((a) - 0.5)
#ifdef MN_SM4
#define BRANCH [branch]
#else
#define BRANCH
#endif
#endif

float hash12(float2 p) {
    float3 q = frac(float3(p.x, p.y, p.x) * 0.1031);
    q += dot(q, float3(q.y, q.z, q.x) + 33.33);
    return frac((q.x + q.y) * q.z);
}

float luma(float3 c) {
    return dot(c, float3(0.2126, 0.7152, 0.0722));
}

#ifdef MN_PS
DECL_TEX(0)
DECL_TEX(1)
DECL_TEX(2)

float3 sun_dir() { return pc[0].xyz; }
float3 cam_local() { return pc[6].xyz; }

float3 sky_base(float3 d) {
    float up = saturate(d.y);
    float3 c = lerp(pc[8].rgb, pc[7].rgb, sqrt(up));
    float below = saturate(-d.y * 4.0);
    c = lerp(c, pc[3].rgb * 1.2 + pc[8].rgb * 0.3, below);
    float mu = saturate(dot(d, sun_dir()));
    float glow = pow(mu, 6.0) * (1.0 - up * 0.6);
    c += pc[5].rgb * glow * 0.8;
    return c;
}

float fog_amount(float3 lp, float3 cam) {
    float3 v = lp - cam;
    float dist = length(v);
    float k = pc[5].w;
    float h0 = max(cam.y - pc[9].w, 0.0);
    float dy = v.y;
    float hf = exp(-k * h0) * (abs(dy) > 0.01 ? (1.0 - exp(-k * dy)) / (k * dy) : 1.0);
    return 1.0 - exp(-pc[4].w * dist * hf);
}

float3 fog_color(float3 d) {
    return lerp(pc[4].rgb, pc[5].rgb, pow(saturate(dot(d, sun_dir())), 8.0));
}

float3 fog_apply(float3 c, float3 lp, float3 cam) {
    return lerp(c, fog_color(normalize(lp - cam)), fog_amount(lp, cam));
}

float shadow_tap(float3 sc) {
    float2 texel = pc[9].xy;
    float2 t = sc.xy / texel - 0.5;
    float2 f = frac(t);
    float2 b = (floor(t) + 0.5) * texel;
    float z = sc.z;
    float s00 = step(z, TEXLOD(1, b, 0.0).r);
    float s10 = step(z, TEXLOD(1, b + float2(texel.x, 0.0), 0.0).r);
    float s01 = step(z, TEXLOD(1, b + float2(0.0, texel.y), 0.0).r);
    float s11 = step(z, TEXLOD(1, b + texel, 0.0).r);
    return lerp(lerp(s00, s10, f.x), lerp(s01, s11, f.x), f.y);
}

#ifdef S_CASCADE2
#define CASCADE_W 0.25
#else
#define CASCADE_W 0.5
#endif

float inside_cascade(float3 sc, float x0) {
    float m = pc[9].x * 2.0;
    return step(abs(sc.x - x0 - CASCADE_W), CASCADE_W - m) * step(abs(sc.y - 0.5), 0.5 - m) * step(sc.z, 0.999);
}

float shadow_at(float3 s0, float3 s1) {
    float vis = 1.0;
#ifdef S_CASCADES
    float i0 = inside_cascade(s0, 0.0);
    BRANCH if (i0 > 0.5) {
        vis = shadow_tap(s0);
    } else {
#ifdef S_CASCADE2
        float i1 = inside_cascade(s1, 0.5);
        BRANCH if (i1 > 0.5) {
            vis = shadow_tap(s1);
        }
#endif
    }
#endif
    return lerp(1.0, vis, pc[0].w);
}

float3 point_lights(float3 lp, float3 n, float wrap) {
    float3 sum = F3(0.0);
    for (int i = 0; i < 4; i++) {
        if (float(i) >= pc[26].x) {
            break;
        }
        float4 a = pc[12 + i * 3];
        float4 b = pc[13 + i * 3];
        float4 c = pc[14 + i * 3];
        float3 l = a.xyz - lp;
        float d2 = dot(l, l);
        float3 ld = l * rsqrt(max(d2, 0.0001));
        float att = saturate(1.0 - d2 * a.w);
        att *= att;
        float cone = saturate((dot(-ld, c.xyz) - b.w) * c.w);
        float nl = saturate((dot(n, ld) + wrap) / (1.0 + wrap));
        sum += b.rgb * (att * cone * nl);
    }
    return sum;
}

struct Surf {
    float3 albedo;
    float3 n;
    float ao;
    float rough;
    float metal;
    float emis;
    float cls;
    float wrap;
    float coat;
};

float is_cls(float c, float k) {
    return step(abs(c - k), 0.5);
}

void surface_detail(inout Surf s, float3 lp, float2 uv, float base_h) {
    float3 an = abs(s.n);
    float wall = step(an.y, max(an.x, an.z));
    float2 puv = an.y > max(an.x, an.z) ? lp.xz : (an.x > an.z ? lp.zy : lp.xy);
    float u = puv.x;
    float4 nz = TEX(0, puv * 0.0625);
    float4 nf = TEX(0, puv * 0.5);
    float4 ng = TEX(0, puv * 4.0);
    float ns = TEX(0, float2(u * 0.5, lp.y * 0.03)).b;
    float fw = max(length(ddx(lp)), length(ddy(lp)));
    float4 mid = float4(0.5, 0.5, 0.5, 0.5);
    ng = lerp(mid, ng, 1.0 - smoothstep(0.05, 0.25, fw));
    nf = lerp(mid, nf, 1.0 - smoothstep(0.5, 2.5, fw));
    float c = s.cls;
    float h = lp.y - base_h;
    float wet = pc[2].w;
    BRANCH if (c < 0.5 || is_cls(c, 1.0) > 0.5 || is_cls(c, 16.0) > 0.5) {
        float stain = smoothstep(0.35, 0.75, nz.r) * 0.18 + (nf.g - 0.5) * 0.12;
        float streak = smoothstep(0.55, 0.9, ns) * wall * 0.2;
        float grime = saturate(1.0 - h / 2.2) * wall * 0.35 * (0.6 + nf.r * 0.8);
        float k = 1.0 - stain - streak - grime + (ng.b - 0.5) * 0.06;
        s.albedo *= k;
        s.albedo = lerp(s.albedo, s.albedo * float3(0.9, 0.86, 0.78), grime);
        s.rough = saturate(s.rough + grime * 0.2);
    } else if (is_cls(c, 2.0) > 0.5 || is_cls(c, 17.0) > 0.5) {
        float course = 0.5;
        float row = floor(lp.y / course);
        float len = 0.5 + hash12(float2(row, 3.0)) * 0.5;
        float col = floor(u / len + hash12(float2(row, 7.0)));
        float2 cellf = float2(frac(u / len + hash12(float2(row, 7.0))), frac(lp.y / course));
        float fade = 1.0 - smoothstep(0.05, 0.16, fw);
        float mortar = (1.0 - smoothstep(0.0, 0.06, cellf.y) * smoothstep(1.0, 0.94, cellf.y) * smoothstep(0.0, 0.04, cellf.x) * smoothstep(1.0, 0.96, cellf.x)) * wall * is_cls(c, 2.0) * fade;
        float tone = lerp(0.97, 0.82 + hash12(float2(row, col)) * 0.3, fade);
        float strata = is_cls(c, 17.0) * (sin(lp.y * 3.0 + nz.g * 6.0) * 0.08);
        s.albedo *= lerp(tone, 1.0, is_cls(c, 17.0)) * (0.85 + nf.r * 0.3) + strata;
        s.albedo = lerp(s.albedo, F3(0.32) * (0.8 + ng.g * 0.4), mortar * 0.8);
        s.ao *= 1.0 - mortar * 0.35;
        s.albedo *= 1.0 - saturate(1.0 - h / 1.5) * wall * 0.25;
    } else if (is_cls(c, 3.0) > 0.5) {
        float row = floor(lp.y / 0.0625);
        float off = frac(row * 0.5) * 0.25;
        float col = floor((u + off) / 0.25);
        float2 cellf = float2(frac((u + off) / 0.25), frac(lp.y / 0.0625));
        float fade = 1.0 - smoothstep(0.006, 0.02, fw);
        float mortar = (1.0 - step(0.04, cellf.x) * step(0.16, cellf.y)) * fade + 0.17 * (1.0 - fade);
        float tone = lerp(0.95, 0.75 + hash12(float2(row, col)) * 0.4, fade);
        s.albedo *= tone * (0.9 + ng.r * 0.2);
        s.albedo = lerp(s.albedo, float3(0.55, 0.52, 0.48), mortar * wall);
        s.albedo *= 1.0 - saturate(1.0 - h / 1.8) * wall * 0.25;
    } else if (is_cls(c, 12.0) > 0.5) {
        float along = an.x > an.z ? lp.z : lp.x;
        float fade = 1.0 - smoothstep(0.02, 0.07, fw);
        float barrel = lerp(0.5, sin(along * 31.4159) * 0.5 + 0.5, fade);
        float rowline = smoothstep(0.75, 1.0, frac(lp.y * 3.0 + nf.b * 0.1)) * fade;
        float tone = lerp(0.97, 0.8 + hash12(float2(floor(along * 5.0), floor(lp.y * 3.0))) * 0.35, fade);
        s.albedo *= tone * (0.7 + barrel * 0.35) * (1.0 - rowline * 0.35) * (0.8 + nz.r * 0.35);
        s.ao *= 0.75 + barrel * 0.25;
    } else if (is_cls(c, 5.0) > 0.5) {
        float grain = (ng.b - 0.5) * 0.22 + (nf.g - 0.5) * 0.12;
        float lane = abs(frac(uv.x / 3.5 + 0.5) - 0.5) * 3.5;
        float track = smoothstep(0.5, 0.0, abs(lane - 0.9)) * 0.12;
        float patch_ = smoothstep(0.6, 0.66, nz.g) * 0.15;
        s.albedo *= 1.0 + grain - patch_ - track;
        float puddle = smoothstep(0.55, 0.7, nz.b + wet * 0.3) * wet;
        s.rough = lerp(s.rough, 0.04, puddle);
        s.albedo *= 1.0 - puddle * 0.3;
    } else if (is_cls(c, 6.0) > 0.5 || is_cls(c, 18.0) > 0.5 || is_cls(c, 15.0) > 0.5) {
        float3 dirt = float3(0.42, 0.33, 0.22);
        float bare = smoothstep(0.55, 0.8, nz.r + nf.b * 0.2) * is_cls(c, 6.0);
        s.albedo *= 0.75 + nf.g * 0.4 + (ng.r - 0.5) * 0.25;
        s.albedo = lerp(s.albedo, dirt * luma(s.albedo) * 2.2, bare * 0.6);
        s.albedo *= 1.0 + is_cls(c, 15.0) * (sin(u * 9.0 + nf.r * 8.0) * 0.06);
    } else if (is_cls(c, 13.0) > 0.5) {
        s.albedo *= 0.7 + nf.r * 0.5;
        s.wrap = 0.6;
    } else if (is_cls(c, 7.0) > 0.5) {
        s.coat = 1.0;
        s.albedo *= 0.96 + ng.b * 0.08 * s.metal;
    } else if (is_cls(c, 4.0) > 0.5) {
        s.coat = 1.0;
        float cellx = floor(u / 1.4);
        float celly = floor(lp.y / 3.0);
        float on = step(hash12(float2(cellx, celly)), pc[7].w * 0.55) * step(0.01, s.emis);
        s.emis = on * (0.15 + hash12(float2(celly, cellx)) * 0.25);
        s.albedo = lerp(s.albedo, float3(1.0, 0.72, 0.42), on);
    } else if (is_cls(c, 8.0) > 0.5) {
        s.wrap = 0.45;
    } else if (is_cls(c, 11.0) > 0.5) {
        s.albedo *= 0.85 + sin(u * 40.0 + nf.r * 12.0) * 0.08 * (1.0 - smoothstep(0.02, 0.06, fw)) + nf.g * 0.15;
    } else if (is_cls(c, 9.0) > 0.5 || is_cls(c, 23.0) > 0.5 || is_cls(c, 21.0) > 0.5 || is_cls(c, 22.0) > 0.5) {
        s.wrap = 0.25;
        s.albedo *= 0.94 + ng.r * 0.12;
    }
    float up = saturate(s.n.y * 2.0 - 0.5);
    float wetk = wet * lerp(0.35, 1.0, up) * step(c, 18.5) * (1.0 - is_cls(c, 4.0)) * (1.0 - is_cls(c, 8.0));
    s.albedo *= 1.0 - wetk * 0.35;
    s.rough = lerp(s.rough, min(s.rough, 0.12), wetk);
}

float3 shade(Surf s, float3 lp, float3 sh0, float3 sh1) {
    float3 cam = cam_local();
    float3 v = normalize(cam - lp);
    float3 n = s.n;
    float3 l = sun_dir();
    float shadow = shadow_at(sh0, sh1);
    float ndl = dot(n, l);
    float diff = saturate((ndl + s.wrap) / (1.0 + s.wrap));
    float back = s.wrap > 0.5 ? pow(saturate(dot(-v, l)), 4.0) * 0.5 : 0.0;
    float3 amb = lerp(pc[3].rgb, pc[2].rgb, n.y * 0.5 + 0.5) * s.ao;
    float3 dlt = pc[1].rgb * (diff + back) * shadow;
    float3 pl = point_lights(lp, n, s.wrap);
    float3 col = s.albedo * (1.0 - s.metal * 0.85) * (amb + dlt + pl);
    float3 sk = float3(1.0, 0.72, 0.6) * s.wrap * (1.0 - diff) * diff * 0.6 * pc[1].rgb * step(7.5, s.cls) * step(s.cls, 8.5);
    col += s.albedo * sk;
    float3 h = normalize(l + v);
    float gloss = 1.0 - s.rough;
    float spow = exp2(gloss * 11.0 + 1.0);
    float nv = saturate(dot(n, v));
    float fres = pow(1.0 - nv, 5.0);
    float3 f0 = lerp(F3(0.04), s.albedo, s.metal);
    float3 fr = f0 + (F3(1.0) - f0) * fres * gloss;
    float spec = pow(saturate(dot(n, h)), spow) * (spow + 8.0) * 0.04 * saturate(ndl * 4.0);
    col += dlt * fr * spec / max(diff + back, 0.05) * saturate(ndl);
    float refl = gloss * gloss * (1.0 + s.coat);
    BRANCH if (refl > 0.05) {
        float3 r = reflect(-v, n);
        col += sky_base(r) * s.ao * fr * refl;
    }
    col += s.albedo * s.emis * 4.0;
    return col;
}
#endif
#ifdef MN_PS
float3 sky_full(float3 d) {
    float3 c = sky_base(d);
    float up = max(d.y, 0.0);
    float mu = dot(d, sun_dir());
    float clear = 1.0 - pc[3].w * 0.9;
    float disk = smoothstep(pc[10].w, pc[10].w + 0.00003, mu) * step(0.0, sun_dir().y + 0.02);
    c += pc[1].rgb * disk * 30.0 * clear;
    float2 sc = floor(float2(atan2(d.z, d.x) * 300.0, d.y * 400.0));
    float star = step(0.9965, hash12(sc)) * hash12(sc + 7.0) * pc[11].w * up * clear;
    c += F3(star * 1.5);
    float t = 1600.0 / max(d.y, 0.03);
    float2 p = d.xz * t + pc[10].xy;
    float cov = TEX(0, p * 0.00012).r * 0.65 + TEX(0, p * 0.0005).g * 0.35;
    float cover = pc[8].w;
    float cl = smoothstep(1.0 - cover, 1.15 - cover * 0.6, cov) * smoothstep(0.0, 0.12, d.y);
    float3 lit = pc[2].rgb * 1.6 + pc[1].rgb * (0.55 + pow(saturate(mu), 6.0) * 1.2);
    float3 cloud = lerp(lit, pc[3].rgb * 1.5 + pc[8].rgb * 0.4, saturate(cov - 0.4) * 1.2 * (0.4 + pc[3].w * 0.6));
    c = lerp(c, cloud, cl * 0.92);
    float haze = pow(1.0 - saturate(d.y), 6.0) * saturate(pc[4].w * 2500.0);
    return lerp(c, fog_color(d), haze);
}
#endif
