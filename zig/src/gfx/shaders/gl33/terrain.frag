uniform sampler2D u_tex1;
uniform sampler2D u_tex2;
uniform sampler2D u_tex3;

vec3 layer(sampler2D s, vec2 p) {
    return mix(texture(s, p).rgb, texture(s, p * 0.27).rgb, 0.45);
}

void main() {
    vec4 wts = max(v_color, vec4(0.0));
    wts /= max(dot(wts, vec4(1.0)), 1e-4);
    vec2 p = v_wpos.xz * u_params0.x;
    vec3 c = layer(u_tex0, p) * wts.x + layer(u_tex1, p) * wts.y + layer(u_tex2, p) * wts.z + layer(u_tex3, p) * wts.w;
    vec3 albedo = toLinear(c * v_tint.rgb);
    vec3 n = normalize(v_normal);
    float rough = v_extra.x;
    float wet = clamp(u_weather.y, 0.0, 1.0) * clamp(n.y, 0.0, 1.0);
    albedo *= 1.0 - 0.3 * wet;
    rough *= 1.0 - 0.6 * wet;
    vec3 col = shadeSurface(v_wpos, n, albedo, rough, 0.0, v_extra.w, 0.0);
    o_color = vec4(applyFog(col, v_wpos), 1.0);
}
