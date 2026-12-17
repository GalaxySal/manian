in vec2 v_uv;
uniform sampler2D u_tex0;
uniform vec4 u_params0;

void main() {
#if defined(FOLIAGE) || defined(CUTOUT)
    if (texture(u_tex0, v_uv * u_params0.xy).a < 0.5) discard;
#endif
}
