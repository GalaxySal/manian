//! Backend conformance scene. Expected image: red square top-left, magenta square top-right,
//! white disc bottom-right, checkered spinning cube centre, five green cubes in front,
//! yellow bar on the right bent 45 degrees toward the centre at mid height.

use manian::ffi::{self, Draw, Gfx};
use manian::gfx::{Instance, SkinVertex, UiVertex, Vertex, as_bytes, material, pack_normal, shader, Material};
use manian::math::{Mat4, Quat, Vec3, smoothstep, vec3};

const HLSL: &str = include_str!("../shaders/check.hlsl");
const GLSL: &str = include_str!("../shaders/check.glsl");

fn cube() -> (Vec<Vertex>, Vec<u16>) {
    let mut v = Vec::new();
    let mut idx = Vec::new();
    let dirs = [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z];
    for n in dirs {
        let vv = if n.y > 0.5 {
            vec3(0.0, 0.0, -1.0)
        } else if n.y < -0.5 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        let u = vv.cross(n);
        let base = u16::try_from(v.len()).unwrap_or(0);
        for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let p = (n + u * a + vv * b) * 0.5;
            v.push(Vertex {
                pos: p.to_array(),
                normal: pack_normal(n, 1.0),
                uv: [(a + 1.0) * 0.5, 1.0 - (b + 1.0) * 0.5],
                color: [255, 255, 255, 255],
                material: material(0.5, 0.0, 0.0, Material::Generic),
            });
        }
        idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    (v, idx)
}

fn bar() -> (Vec<SkinVertex>, Vec<u16>) {
    let mut v = Vec::new();
    let mut idx = Vec::new();
    let segs = 8u16;
    let sides = [(Vec3::X, Vec3::Z), (Vec3::Z, -Vec3::X), (-Vec3::X, -Vec3::Z), (-Vec3::Z, Vec3::X)];
    for (n, t) in sides {
        let base = u16::try_from(v.len()).unwrap_or(0);
        for s in 0..=segs {
            let y = 2.0 * f32::from(s) / f32::from(segs);
            let w1 = smoothstep(0.8, 1.2, y);
            for e in [-1.0f32, 1.0] {
                let p = n * 0.15 + t * (0.15 * e) + vec3(0.0, y, 0.0);
                v.push(SkinVertex {
                    pos: p.to_array(),
                    normal: pack_normal(n, 1.0),
                    uv: [0.0, 0.0],
                    color: [240, 200, 40, 255],
                    material: material(0.5, 0.0, 0.0, Material::Generic),
                    bones: [0, 1, 0, 0],
                    weights: [((1.0 - w1) * 255.0) as u8, (w1 * 255.0) as u8, 0, 0],
                });
            }
        }
        for s in 0..segs {
            let a = base + s * 2;
            idx.extend_from_slice(&[a, a + 1, a + 3, a, a + 3, a + 2]);
        }
    }
    (v, idx)
}

fn checker() -> (Vec<u8>, u32) {
    let mut data = Vec::new();
    let mut size = 64u32;
    let mut levels = 0;
    while size >= 1 {
        for y in 0..size {
            for x in 0..size {
                let cell = (x * 8 / size + y * 8 / size).is_multiple_of(2);
                let c: [u8; 4] = if cell { [230, 230, 230, 255] } else { [40, 90, 200, 255] };
                data.extend_from_slice(&c);
            }
        }
        levels += 1;
        if size == 1 {
            break;
        }
        size /= 2;
    }
    (data, levels)
}

fn disc() -> Vec<u8> {
    let mut d = Vec::with_capacity(64 * 64);
    for y in 0..64 {
        for x in 0..64 {
            let dx = x as f32 - 31.5;
            let dy = y as f32 - 31.5;
            let r = (dx * dx + dy * dy).sqrt();
            d.push(((30.0 - r).clamp(0.0, 1.0) * 255.0) as u8);
        }
    }
    d
}

fn quad(out: &mut Vec<UiVertex>, x0: f32, y0: f32, x1: f32, y1: f32, color: [u8; 4]) {
    for (x, y, u, v) in [(x0, y0, 0.0, 0.0), (x1, y0, 1.0, 0.0), (x1, y1, 1.0, 1.0), (x0, y1, 0.0, 1.0)] {
        out.push(UiVertex { pos: [x, y], uv: [u, v], color });
    }
}

fn pixel_fix(backend: u32, w: u32, h: u32) -> Mat4 {
    if backend == ffi::BACKEND_D3D9 {
        Mat4::translation(vec3(-1.0 / w.max(1) as f32, 1.0 / h.max(1) as f32, 0.0))
    } else {
        Mat4::IDENTITY
    }
}

fn ortho(backend: u32, w: u32, h: u32) -> [[f32; 4]; 4] {
    (pixel_fix(backend, w, h) * Mat4::orthographic(0.0, w as f32, h as f32, 0.0, -1.0, 1.0)).rows()
}

struct Programs {
    lit: u32,
    inst: u32,
    skin: u32,
    solid: u32,
    ui: u32,
    post: u32,
}

fn programs(gfx: &Gfx) -> Result<Programs, String> {
    Ok(Programs {
        lit: shader::create(gfx, ffi::LAYOUT_STATIC, HLSL, GLSL, &["V_LIT"])?,
        inst: shader::create(gfx, ffi::LAYOUT_STATIC_INST, HLSL, GLSL, &["V_INST"])?,
        skin: shader::create(gfx, ffi::LAYOUT_SKIN, HLSL, GLSL, &["V_SKIN"])?,
        solid: shader::create(gfx, ffi::LAYOUT_UI, HLSL, GLSL, &["V_SOLID"])?,
        ui: shader::create(gfx, ffi::LAYOUT_UI, HLSL, GLSL, &["V_UI"])?,
        post: shader::create(gfx, ffi::LAYOUT_UI, HLSL, GLSL, &["V_POST"])?,
    })
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let pref = match args.get(1).map(String::as_str) {
        Some("d3d10") => ffi::BACKEND_D3D10,
        Some("gl33") => ffi::BACKEND_GL33,
        Some("d3d9") => ffi::BACKEND_D3D9,
        _ => ffi::BACKEND_AUTO,
    };
    let frames: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let Some(platform) = ffi::Platform::open("Manian gfxcheck", 960, 540, ffi::WINDOW_WINDOWED) else {
        eprintln!("window failed");
        return;
    };
    let (mut w, mut h) = platform.window_size();
    let gfx = match Gfx::init(&platform, pref, w, h, true) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("gfx init failed: {e}");
            return;
        }
    };
    let name = match gfx.backend {
        ffi::BACKEND_D3D10 => "d3d10",
        ffi::BACKEND_GL33 => "gl33",
        _ => "d3d9",
    };
    println!("backend {name} adapter '{}' vram {} MB float_rt {} inst {}", gfx.caps.adapter_name(), gfx.caps.vram_mb, gfx.caps.float_targets, gfx.caps.instancing);
    let p = match programs(&gfx) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("shader error: {e}");
            return;
        }
    };

    let (cv, ci) = cube();
    let cube_vb = gfx.buffer_create(ffi::BUF_VERTEX, as_bytes(&cv), false);
    let cube_ib = gfx.buffer_create(ffi::BUF_INDEX16, as_bytes(&ci), false);
    let (bv, bi) = bar();
    let bar_vb = gfx.buffer_create(ffi::BUF_VERTEX, as_bytes(&bv), false);
    let bar_ib = gfx.buffer_create(ffi::BUF_INDEX16, as_bytes(&bi), false);
    let mut inst = Vec::new();
    for i in 0..5 {
        let m = Mat4::from_trs(vec3(-2.0 + i as f32, 0.2, 2.0), Quat::from_yaw(i as f32 * 0.3), Vec3::splat(0.4));
        inst.push(Instance { rows: m.rows3(), tint: [0.2, 0.85, 0.3, 1.0] });
    }
    let inst_vb = gfx.buffer_create(ffi::BUF_VERTEX, as_bytes(&inst), false);
    let ui_ib = gfx.buffer_create(ffi::BUF_INDEX16, as_bytes(&[0u16, 1, 2, 0, 2, 3]), false);
    let ui_vb = gfx.buffer_create_empty(ffi::BUF_VERTEX, 64 * 4 * std::mem::size_of::<UiVertex>() as u32);
    let (tex, levels) = checker();
    let checker_tex = gfx.texture_create(64, 64, ffi::FMT_RGBA8, levels, Some(&tex));
    let disc_tex = gfx.texture_create(64, 64, ffi::FMT_R8, 1, Some(&disc()));
    let rt_fmt = if gfx.caps.float_targets != 0 { ffi::FMT_RGBA16F } else { ffi::FMT_RGBA8 };
    let mut rt = gfx.target_create(w, h, rt_fmt, true);
    if [cube_vb, cube_ib, bar_vb, bar_ib, inst_vb, ui_ib, ui_vb, checker_tex, disc_tex, rt].contains(&0) {
        eprintln!("resource creation failed: {}", ffi::gfx_error());
        return;
    }

    let start = platform.time_ns();
    let mut events = Vec::new();
    let mut frame = 0u32;
    let mut ui = Vec::new();
    'run: loop {
        platform.poll(&mut events);
        for e in &events {
            match e.kind {
                ffi::EV_CLOSE => break 'run,
                ffi::EV_KEY_DOWN if e.a == 0x1B => break 'run,
                ffi::EV_RESIZE => {
                    w = e.a.max(1) as u32;
                    h = e.b.max(1) as u32;
                    gfx.resize(w, h);
                    gfx.target_destroy(rt);
                    rt = gfx.target_create(w, h, rt_fmt, true);
                }
                _ => {}
            }
        }
        let t = (platform.time_ns().saturating_sub(start)) as f32 * 1e-9;
        if !gfx.frame_begin() {
            continue;
        }

        ui.clear();
        quad(&mut ui, 10.0, 10.0, 90.0, 90.0, [230, 30, 30, 255]);
        quad(&mut ui, 0.0, 0.0, w as f32, h as f32, [255, 255, 255, 255]);
        quad(&mut ui, 0.0, 0.0, w as f32, h as f32, [230, 40, 230, 255]);
        quad(&mut ui, w as f32 - 110.0, h as f32 - 110.0, w as f32 - 10.0, h as f32 - 10.0, [255, 255, 255, 255]);
        gfx.buffer_update(ui_vb, 0, as_bytes(&ui));
        let ui_draw = |q: i32| Draw { vertex_buffer: ui_vb, index_buffer: ui_ib, index_count: 6, base_vertex: q * 4, ..Draw::default() };

        gfx.begin_pass(rt, ffi::CLEAR_COLOR | ffi::CLEAR_DEPTH, [0.05, 0.08, 0.15, 1.0], 1.0);
        gfx.viewport(0, 0, w, h);
        let proj = pixel_fix(gfx.backend, w, h) * Mat4::perspective(1.05, w as f32 / h.max(1) as f32, 0.1, 100.0);
        let vp = proj * Mat4::look_at(vec3(0.0, 2.5, 7.0), vec3(0.0, 0.8, 0.0), Vec3::Y);
        let l = vec3(0.4, 0.8, 0.45).normalize_or(Vec3::Y);
        gfx.render_state(ffi::BLEND_OPAQUE, ffi::DEPTH_WRITE, ffi::CULL_BACK);

        let model = Mat4::from_trs(vec3(0.0, 1.0, 0.0), Quat::from_euler_yxz(t * 0.7, 0.4, 0.0), Vec3::splat(1.4));
        let mut vc = vp.rows().to_vec();
        vc.extend_from_slice(&model.rows());
        gfx.bind_program(p.lit);
        gfx.constants(ffi::STAGE_VS, 0, &vc);
        gfx.constants(ffi::STAGE_PS, 0, &[[l.x, l.y, l.z, 0.0], [1.0, 0.0, 0.0, 0.0]]);
        gfx.bind_texture(0, checker_tex, ffi::SAMPLER_ANISO_WRAP);
        gfx.draw(&Draw { vertex_buffer: cube_vb, index_buffer: cube_ib, index_count: 36, ..Draw::default() });

        gfx.bind_program(p.inst);
        gfx.constants(ffi::STAGE_VS, 0, &vp.rows());
        gfx.constants(ffi::STAGE_PS, 0, &[[l.x, l.y, l.z, 0.0], [1.0, 0.0, 0.0, 0.0]]);
        gfx.draw(&Draw { vertex_buffer: cube_vb, index_buffer: cube_ib, index_count: 36, instance_buffer: inst_vb, instance_count: 5, ..Draw::default() });

        let b0 = Mat4::translation(vec3(3.0, 0.0, 0.0));
        let b1 = b0 * Mat4::translation(vec3(0.0, 1.0, 0.0)) * Mat4::from_quat(Quat::from_axis_angle(Vec3::Z, 0.785)) * Mat4::translation(vec3(0.0, -1.0, 0.0));
        let mut sc = vp.rows().to_vec();
        sc.extend_from_slice(&[[0.0; 4]; 4]);
        sc.extend_from_slice(&b0.rows3());
        sc.extend_from_slice(&b1.rows3());
        gfx.bind_program(p.skin);
        gfx.constants(ffi::STAGE_VS, 0, &sc);
        gfx.draw(&Draw { vertex_buffer: bar_vb, index_buffer: bar_ib, index_count: u32::try_from(bi.len()).unwrap_or(0), ..Draw::default() });

        gfx.render_state(ffi::BLEND_ALPHA, ffi::DEPTH_OFF, ffi::CULL_NONE);
        gfx.bind_program(p.solid);
        gfx.constants(ffi::STAGE_VS, 0, &ortho(gfx.backend, w, h));
        gfx.draw(&ui_draw(0));

        gfx.begin_pass(0, ffi::CLEAR_COLOR | ffi::CLEAR_DEPTH, [0.0, 0.0, 0.0, 1.0], 1.0);
        gfx.viewport(0, 0, w, h);
        gfx.render_state(ffi::BLEND_OPAQUE, ffi::DEPTH_OFF, ffi::CULL_NONE);
        gfx.bind_program(p.post);
        gfx.constants(ffi::STAGE_VS, 0, &ortho(gfx.backend, w, h));
        gfx.bind_texture(0, gfx.target_texture(rt), ffi::SAMPLER_LINEAR_CLAMP);
        gfx.draw(&ui_draw(1));

        gfx.render_state(ffi::BLEND_ALPHA, ffi::DEPTH_OFF, ffi::CULL_NONE);
        gfx.bind_program(p.solid);
        gfx.constants(ffi::STAGE_VS, 0, &ortho(gfx.backend, w, h));
        gfx.scissor(w as i32 - 60, 10, 50, 50);
        gfx.draw(&ui_draw(2));
        gfx.scissor(0, 0, 0, 0);

        gfx.bind_program(p.ui);
        gfx.constants(ffi::STAGE_VS, 0, &ortho(gfx.backend, w, h));
        gfx.bind_texture(0, disc_tex, ffi::SAMPLER_LINEAR_CLAMP);
        gfx.draw(&ui_draw(3));

        frame += 1;
        if frames > 0 && frame == frames {
            if let Some((sw, sh, px)) = gfx.screenshot() {
                if let Some(png) = manian::png::encode_rgba(sw, sh, &px) {
                    let path = format!("target/gfxcheck-{name}.png");
                    match std::fs::write(&path, png) {
                        Ok(()) => println!("wrote {path} ({sw}x{sh})"),
                        Err(e) => eprintln!("write failed: {e}"),
                    }
                }
            } else {
                eprintln!("screenshot failed: {}", ffi::gfx_error());
            }
        }
        gfx.frame_end(true);
        if frames > 0 && frame >= frames {
            break;
        }
    }
    for prog in [p.lit, p.inst, p.skin, p.solid, p.ui, p.post] {
        gfx.program_destroy(prog);
    }
    for b in [cube_vb, cube_ib, bar_vb, bar_ib, inst_vb, ui_ib, ui_vb] {
        gfx.buffer_destroy(b);
    }
    gfx.texture_destroy(checker_tex);
    gfx.texture_destroy(disc_tex);
    gfx.target_destroy(rt);
}
