void main() {
    vec4 t = texture(u_tex0, v_uv * u_params0.xy);
    vec3 base = toLinear(t.rgb * v_color.rgb * v_tint.rgb);
    float alpha = clamp(v_color.a * v_tint.a, 0.0, 1.0);
    vec3 n = frontNormal();
    vec3 v = normalize(u_camera_pos.xyz - v_wpos);
    float nov = clamp(dot(n, v), 0.0, 1.0);
    float f = 0.04 + 0.96 * pow(1.0 - nov, 5.0);
    vec3 l = u_sun_dir.xyz;
    float ndl = max(dot(n, l), 0.0);
    vec3 sun = u_sun_color.rgb * max(u_sun_dir.w, 0.0);
    float sh = ndl > 0.0 ? sunShadow(v_wpos, n, ndl) : 0.0;
    vec3 lit = base * (hemiAmbient(n) + sun * ndl * sh * (1.0 / PI));
    vec3 r = reflect(-v, n);
    vec3 refl = skyBase(r) * f + sun * pow(max(dot(r, l), 0.0), 900.0) * 40.0 * sh;
    vec3 emis = base * v_extra.z * 4.0 * (1.0 + v_params.x * 8.0) * nightGlow();
    float outA = clamp(alpha + f * (1.0 - alpha), 0.0, 1.0);
    vec3 col = (lit * alpha + refl + emis) / max(outA, 1e-3);
    o_color = vec4(applyFog(col, v_wpos), outA);
}
