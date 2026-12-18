//@vs
layout(location = 0) in vec2 a_pos;
layout(location = 2) in vec2 a_uv;
out vec4 v_uv;

void main() {
    v_uv = vec4(a_uv, 0.0, 0.0);
    MN_OUT_POS(vec4(a_pos + vc[0].xy, 0.5, 1.0));
}

//@ps
in vec4 v_uv;

void main() {
    mn_target = post_main(v_uv.xy);
}
