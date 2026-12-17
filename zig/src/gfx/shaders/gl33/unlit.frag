void main() {
    vec4 c = texture(u_tex0, v_uv * u_params0.xy) * v_color * v_tint;
    if (u_flags.x > 0.5 && c.a < 0.5) discard;
    vec3 col = toLinear(c.rgb) * (1.0 + v_params.x * 8.0);
    float f = fogFactor(v_wpos);
    if (u_flags.y > 0.5) {
        col *= 1.0 - f;
    } else if (f > 0.0) {
        col = mix(col, fogTint(normalize(v_wpos - u_camera_pos.xyz)), f);
    }
    o_color = vec4(col, c.a);
}
