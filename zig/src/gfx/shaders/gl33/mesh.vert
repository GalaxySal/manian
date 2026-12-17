layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec4 a_normal;
layout(location = 2) in vec4 a_color;
layout(location = 3) in vec2 a_uv;
layout(location = 4) in vec4 a_extra;
#ifdef SKINNED
layout(location = 5) in uvec4 a_bones;
layout(location = 6) in vec4 a_weights;
uniform vec4 u_bones[192];
#else
layout(location = 7) in vec4 a_row0;
layout(location = 8) in vec4 a_row1;
layout(location = 9) in vec4 a_row2;
layout(location = 10) in vec4 a_tint;
layout(location = 11) in vec4 a_params;
#endif
uniform vec4 u_params0;
#ifdef SHADOW
uniform int u_cascade;
#endif

out vec3 v_wpos;
out vec3 v_normal;
out vec4 v_color;
out vec2 v_uv;
out vec4 v_extra;
out vec4 v_tint;
out vec4 v_params;

void main() {
#ifdef SKINNED
    vec4 r0 = vec4(0.0);
    vec4 r1 = vec4(0.0);
    vec4 r2 = vec4(0.0);
    float total = dot(a_weights, vec4(1.0));
    vec4 wts = total > 1e-4 ? a_weights / total : vec4(1.0, 0.0, 0.0, 0.0);
    for (int k = 0; k < 4; k++) {
        int b = int(min(a_bones[k], 63u)) * 3;
        r0 += u_bones[b] * wts[k];
        r1 += u_bones[b + 1] * wts[k];
        r2 += u_bones[b + 2] * wts[k];
    }
    v_tint = vec4(1.0);
    v_params = vec4(0.0);
#else
    vec4 r0 = a_row0;
    vec4 r1 = a_row1;
    vec4 r2 = a_row2;
    v_tint = a_tint;
    v_params = a_params;
#endif
    vec4 p = vec4(a_pos, 1.0);
    vec3 wp = vec3(dot(r0, p), dot(r1, p), dot(r2, p));
#ifdef FOLIAGE
    float sway = sin(u_camera_pos.w * 1.7 + dot(wp, vec3(0.13, 0.0, 0.11))) * u_weather.w * u_params0.z * a_pos.y;
    wp += vec3(0.8, 0.0, 0.6) * sway;
#endif
    vec3 n = a_normal.xyz * 2.0 - 1.0;
    v_normal = normalize(vec3(dot(r0.xyz, n), dot(r1.xyz, n), dot(r2.xyz, n)));
    v_wpos = wp;
    v_color = a_color;
    v_uv = a_uv;
    v_extra = a_extra;
#ifdef SHADOW
    vec4 cp = u_shadow_vp[u_cascade] * vec4(wp, 1.0);
#else
    vec4 cp = u_view_proj * vec4(wp, 1.0);
#endif
    cp.z = 2.0 * cp.z - cp.w;
    gl_Position = cp;
}
