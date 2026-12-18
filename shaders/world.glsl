//@vs
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec4 a_nrm;
layout(location = 2) in vec2 a_uv;
layout(location = 3) in vec4 a_col;
layout(location = 4) in vec4 a_mat;
#ifdef V_INST
layout(location = 8) in vec4 a_r0;
layout(location = 9) in vec4 a_r1;
layout(location = 10) in vec4 a_r2;
layout(location = 11) in vec4 a_tint;
#endif
#ifdef V_SKIN
layout(location = 5) in vec4 a_bones;
layout(location = 6) in vec4 a_weights;
#endif
out vec4 v_col;
out vec4 v_lp;
out vec4 v_nrm;
out vec4 v_uv;
out vec4 v_mat;
out vec4 v_sh0;
out vec4 v_sh1;

void main() {
    vec4 p = vec4(a_pos, 1.0);
    vec3 n = UNPACK_N(a_nrm);
    vec3 wp;
    vec3 wn;
    vec4 col = a_col * vc[27];
#ifdef V_INST
    wp = vec3(dot(a_r0, p), dot(a_r1, p), dot(a_r2, p)) - vc[7].xyz;
    wn = vec3(dot(a_r0.xyz, n), dot(a_r1.xyz, n), dot(a_r2.xyz, n));
    col *= a_tint;
#elif defined(V_SKIN)
    int b0 = int(a_bones.x * 255.0 + 0.5) * 3 + 30;
    int b1 = int(a_bones.y * 255.0 + 0.5) * 3 + 30;
    int b2 = int(a_bones.z * 255.0 + 0.5) * 3 + 30;
    int b3 = int(a_bones.w * 255.0 + 0.5) * 3 + 30;
    vec4 w = a_weights / max(dot(a_weights, vec4(1.0)), 0.001);
    wp = XFORM3(b0, p) * w.x + XFORM3(b1, p) * w.y + XFORM3(b2, p) * w.z + XFORM3(b3, p) * w.w;
    vec4 n4 = vec4(n, 0.0);
    wn = XFORM3(b0, n4) * w.x + XFORM3(b1, n4) * w.y + XFORM3(b2, n4) * w.z + XFORM3(b3, n4) * w.w;
#else
    wp = XFORM3(4, p);
    wn = XFORM3(4, vec4(n, 0.0));
#endif
    float cls = floor(a_mat.w * 255.0 + 0.5);
    float sway = step(abs(cls - 13.0), 0.5) * vc[14].y * max(a_pos.y, 0.0);
    float ph = vc[7].w * 1.7 + (wp.x + vc[7].x) * 0.21 + (wp.z + vc[7].z) * 0.17;
    wp.xz += vec2(sin(ph), cos(ph * 1.3)) * sway * 0.03;
    float gate = 1.0;
    if (abs(cls - 20.0) < 0.5) {
        gate = vc[15 + int(clamp(a_uv.x, 0.0, 11.0) + 0.5)].x;
    }
    vec4 pos = XFORM4(0, vec4(wp, 1.0));
    pos.z -= vc[14].x * pos.w;
    v_col = col;
    v_lp = vec4(wp, gate);
    v_nrm = vec4(wn, a_nrm.w);
    v_uv = vec4(a_uv, vc[14].z, pos.z / pos.w);
    v_mat = vec4(a_mat.xyz, cls);
    vec3 sn = normalize(wn);
    v_sh0 = vec4(XFORM3(8, vec4(wp + sn * vc[28].x, 1.0)), 0.0);
    v_sh1 = vec4(XFORM3(11, vec4(wp + sn * vc[28].y, 1.0)), 0.0);
    MN_OUT_POS(pos);
}

//@ps
in vec4 v_col;
in vec4 v_lp;
in vec4 v_nrm;
in vec4 v_uv;
in vec4 v_mat;
in vec4 v_sh0;
in vec4 v_sh1;

void main() {
#ifdef W_SHADOW
#ifdef W_ALPHATEST
    vec4 an = TEX(0, v_uv.xy * 1.5);
    vec2 rc = v_uv.xy * 2.0 - 1.0;
    ALPHA_CLIP(v_col.a * (an.a * 1.25 + 0.35 - dot(rc, rc) * 0.55));
#endif
    mn_target = vec4(v_uv.w, v_uv.w, v_uv.w, 1.0);
#elif defined(W_SPRITE)
    vec2 rc = v_uv.xy * 2.0 - 1.0;
    float fall = saturate(1.0 - dot(rc, rc));
    fall *= fall;
    float fog = fog_amount(v_lp.xyz, cam_local());
    vec3 glow = v_col.rgb * v_mat.z * 16.0 * fall * fall * (1.0 - fog);
    mn_target = vec4(glow * pc[6].w, v_col.a * fall);
#elif defined(W_WATER)
    vec3 cam = cam_local();
    vec3 v = normalize(cam - v_lp.xyz);
    float t = pc[1].w;
    vec2 wuv = v_lp.xz;
    vec4 w0 = TEX(0, wuv * 0.03125 + vec2(t * 0.004, t * 0.003));
    vec4 w1 = TEX(0, wuv * 0.125 - vec2(t * 0.011, -t * 0.007));
    vec2 slope = (w0.rg - 0.5) * 0.35 + (w1.gb - 0.5) * 0.25;
    vec3 n = normalize(vec3(slope.x, 1.0, slope.y));
    float nv = saturate(dot(n, v));
    float fres = 0.02 + 0.98 * pow(1.0 - nv, 5.0);
    vec3 r = reflect(-v, n);
    vec3 sky = sky_base(vec3(r.x, abs(r.y), r.z));
    vec3 deep = pc[25].rgb;
    vec3 shallow = pc[24].rgb * (v_col.rgb * v_col.rgb);
    float depthk = saturate(v_col.a);
    vec3 body = mix(shallow, deep, depthk) * (pc[2].rgb + pc[1].rgb * saturate(dot(n, sun_dir())) * 0.4);
    vec3 h = normalize(sun_dir() + v);
    float vis = shadow_at(v_sh0.xyz, v_sh1.xyz);
    float glint = pow(saturate(dot(n, h)), 600.0) * 60.0 * vis;
    vec3 c = mix(body, sky, fres) + pc[1].rgb * glint;
    float foam = smoothstep(0.25, 0.0, depthk) * smoothstep(0.45, 0.7, w1.r);
    c = mix(c, (pc[2].rgb + pc[1].rgb) * 0.8, foam);
    c += point_lights(v_lp.xyz, n, 0.0) * 0.15;
    c = fog_apply(c, v_lp.xyz, cam);
    float a = saturate(depthk * 4.0 + foam + fres);
    mn_target = vec4(c * pc[6].w, a);
#else
    Surf s;
    s.albedo = v_col.rgb * v_col.rgb;
    s.n = normalize(v_nrm.xyz);
    s.ao = v_nrm.w;
    s.rough = v_mat.x;
    s.metal = v_mat.y;
    s.emis = v_mat.z * v_lp.w;
    s.cls = v_mat.w;
    s.wrap = 0.0;
    s.coat = 0.0;
#ifdef W_ALPHATEST
    vec4 an = TEX(0, v_uv.xy * 1.5);
    vec2 rc = v_uv.xy * 2.0 - 1.0;
    ALPHA_CLIP(v_col.a * (an.a * 1.25 + 0.35 - dot(rc, rc) * 0.55));
#endif
    surface_detail(s, v_lp.xyz, v_uv.xy, v_uv.z);
    vec3 c = shade(s, v_lp.xyz, v_sh0.xyz, v_sh1.xyz);
    c = fog_apply(c, v_lp.xyz, cam_local());
    mn_target = vec4(c * pc[6].w, v_col.a);
#endif
}
