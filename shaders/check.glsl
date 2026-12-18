//@vs
#if defined(V_UI) || defined(V_POST) || defined(V_SOLID)
layout(location = 0) in vec2 a_pos;
layout(location = 2) in vec2 a_uv;
layout(location = 3) in vec4 a_col;
#else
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
#endif
out vec4 v_color;
out vec2 v_uv;
out vec3 v_nrm;

void main() {
#if defined(V_UI) || defined(V_POST) || defined(V_SOLID)
    vec4 pos = XFORM4(0, vec4(a_pos, 0.0, 1.0));
    v_color = a_col;
    v_uv = a_uv;
    v_nrm = vec3(0.0, 0.0, 1.0);
#else
    vec4 p = vec4(a_pos, 1.0);
    vec3 n = UNPACK_N(a_nrm);
    vec3 wp;
    vec3 wn;
#ifdef V_INST
    wp = vec3(dot(a_r0, p), dot(a_r1, p), dot(a_r2, p));
    wn = vec3(dot(a_r0.xyz, n), dot(a_r1.xyz, n), dot(a_r2.xyz, n));
    v_color = a_tint;
#elif defined(V_SKIN)
    int b0 = int(a_bones.x * 255.0 + 0.5) * 3 + 8;
    int b1 = int(a_bones.y * 255.0 + 0.5) * 3 + 8;
    wp = XFORM3(b0, p) * a_weights.x + XFORM3(b1, p) * a_weights.y;
    wn = XFORM3(b0, vec4(n, 0.0)) * a_weights.x + XFORM3(b1, vec4(n, 0.0)) * a_weights.y;
    v_color = a_col;
#else
    wp = XFORM3(4, p);
    wn = XFORM3(4, vec4(n, 0.0));
    v_color = a_col;
#endif
    vec4 pos = XFORM4(0, vec4(wp, 1.0));
    v_uv = a_uv;
    v_nrm = wn;
#endif
    MN_OUT_POS(pos);
}

//@ps
in vec4 v_color;
in vec2 v_uv;
in vec3 v_nrm;

void main() {
#ifdef V_SOLID
    mn_target = v_color;
#elif defined(V_UI)
    mn_target = vec4(v_color.rgb, v_color.a * TEX(0, v_uv).r);
#elif defined(V_POST)
    mn_target = vec4(saturate(TEX(0, v_uv).rgb), 1.0);
#else
    vec3 n = normalize(v_nrm);
    float d = saturate(dot(n, pc[0].xyz)) * 0.8 + 0.2;
    vec3 albedo = v_color.rgb;
#ifdef V_LIT
    albedo *= TEX(0, v_uv).rgb;
#endif
    mn_target = vec4(albedo * d * pc[1].x, 1.0);
#endif
}
