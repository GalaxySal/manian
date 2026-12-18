//@vs
layout(location = 0) in vec2 a_pos;
layout(location = 2) in vec2 a_uv;
layout(location = 3) in vec4 a_col;
out vec4 v_col;
out vec4 v_uv;

void main() {
    v_col = a_col;
    v_uv = vec4(a_uv, 0.0, 0.0);
    MN_OUT_POS(XFORM4(0, vec4(a_pos, 0.0, 1.0)));
}

//@ps
in vec4 v_col;
in vec4 v_uv;

void main() {
    vec4 t = TEX(0, v_uv.xy);
#ifdef U_RGBA
    mn_target = v_col * t;
#else
    mn_target = vec4(v_col.rgb, v_col.a * t.r);
#endif
}
