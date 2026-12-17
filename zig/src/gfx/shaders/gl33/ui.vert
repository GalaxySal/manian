layout(location = 0) in vec2 a_pos;
layout(location = 2) in vec4 a_color;
layout(location = 3) in vec2 a_uv;

out vec2 v_uv;
out vec4 v_color;

void main() {
    v_uv = a_uv;
    v_color = a_color;
    vec2 s = max(u_screen.xy, vec2(1.0));
    gl_Position = vec4(2.0 * a_pos.x / s.x - 1.0, 1.0 - 2.0 * a_pos.y / s.y, 0.0, 1.0);
}
