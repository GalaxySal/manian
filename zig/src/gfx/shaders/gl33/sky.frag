in vec2 v_uv;
layout(location = 0) out vec4 o_color;

void main() {
    vec4 p = u_inv_view_proj * vec4(v_uv * 2.0 - 1.0, 1.0, 1.0);
    vec3 rd = normalize(p.xyz / p.w - u_camera_pos.xyz);
    o_color = vec4(skyColor(rd), 1.0);
}
