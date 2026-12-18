//@vs
layout(location = 0) in vec2 a_pos;
layout(location = 2) in vec2 a_uv;
out vec4 v_ray;

void main() {
    vec3 top = mix(vc[1].xyz, vc[2].xyz, a_uv.x);
    vec3 bot = mix(vc[3].xyz, vc[4].xyz, a_uv.x);
    v_ray = vec4(mix(top, bot, a_uv.y), 0.0);
    MN_OUT_POS(vec4(a_pos + vc[0].xy, 1.0, 1.0));
}

//@ps
in vec4 v_ray;

void main() {
    mn_target = vec4(sky_full(normalize(v_ray.xyz)) * pc[6].w, 1.0);
}
