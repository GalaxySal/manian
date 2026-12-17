in vec3 v_wpos;
in vec3 v_normal;
in vec4 v_color;
in vec2 v_uv;
in vec4 v_extra;
in vec4 v_tint;
in vec4 v_params;

layout(location = 0) out vec4 o_color;

uniform sampler2D u_tex0;
uniform vec4 u_params0;
uniform vec4 u_params1;
uniform vec4 u_flags;

vec3 frontNormal() {
    vec3 n = normalize(v_normal);
    return gl_FrontFacing ? n : -n;
}

float nightGlow() {
    return mix(1.0, u_sky_horizon.w, clamp(u_params0.w, 0.0, 1.0));
}
