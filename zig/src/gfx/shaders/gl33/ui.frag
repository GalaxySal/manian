in vec2 v_uv;
in vec4 v_color;

layout(location = 0) out vec4 o_color;

uniform sampler2D u_tex0;
uniform vec4 u_params0;

void main() {
    vec4 t = texture(u_tex0, v_uv);
    o_color = u_params0.x > 0.5 ? vec4(v_color.rgb, v_color.a * t.r) : t * v_color;
}
