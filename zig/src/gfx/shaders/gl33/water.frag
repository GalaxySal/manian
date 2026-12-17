void main() {
    float tm = u_camera_pos.w * u_params0.y;
    vec2 p = v_wpos.xz * u_params0.x;
    vec2 n1 = texture(u_tex0, p + vec2(tm, tm * 0.7)).rg * 2.0 - 1.0;
    vec2 n2 = texture(u_tex0, p * 1.37 + vec2(-tm * 0.8, tm * 0.45)).rg * 2.0 - 1.0;
    vec2 nxy = (n1 + n2) * 0.5;
    vec3 n = normalize(normalize(v_normal) + vec3(nxy.x, 0.0, nxy.y));
    vec3 v = normalize(u_camera_pos.xyz - v_wpos);
    float nov = clamp(dot(n, v), 0.0, 1.0);
    float f = 0.02 + 0.98 * pow(1.0 - nov, 5.0);
    vec3 l = u_sun_dir.xyz;
    vec3 sun = u_sun_color.rgb * max(u_sun_dir.w, 0.0);
    float sh = sunShadow(v_wpos, n, max(dot(n, l), 0.0));
    vec3 deep = u_params1.rgb * (hemiAmbient(vec3(0.0, 1.0, 0.0)) + sun * max(l.y, 0.0) * (0.25 / PI));
    vec3 r = reflect(-v, n);
    vec3 glint = sun * pow(max(dot(r, l), 0.0), 400.0) * 25.0 * sh;
    vec3 col = mix(deep, skyBase(r), f) + glint;
    o_color = vec4(applyFog(col, v_wpos), 0.85 + 0.15 * f);
}
