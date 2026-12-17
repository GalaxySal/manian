void main() {
    vec4 t = texture(u_tex0, v_uv * u_params0.xy);
    vec4 base = t * v_color * v_tint;
#ifdef FOLIAGE
    if (t.a < 0.5) discard;
    vec3 n = frontNormal();
    float cc = 0.0;
#else
    if (u_flags.x > 0.5 && base.a < 0.5) discard;
    vec3 n = normalize(v_normal);
    float cc = clamp(u_params0.z, 0.0, 1.0);
#endif
    vec3 albedo = toLinear(base.rgb);
    float seed = v_params.w;
    albedo *= 1.0 + sin(seed * vec3(31.0, 47.0, 59.0)) * 0.07;
    float rough = v_extra.x;
    float dirt = v_params.y;
    albedo *= 1.0 - 0.55 * dirt;
    rough = mix(rough, 1.0, dirt * 0.6);
    float wet = clamp(u_weather.y, 0.0, 1.0) * clamp(n.y, 0.0, 1.0);
    albedo *= 1.0 - 0.3 * wet;
    rough *= 1.0 - 0.6 * wet;
    vec3 col = shadeSurface(v_wpos, n, albedo, rough, v_extra.y, v_extra.w, cc);
    col += albedo * v_extra.z * 4.0 * (1.0 + v_params.x * 8.0) * nightGlow();
    o_color = vec4(applyFog(col, v_wpos), 1.0);
}
