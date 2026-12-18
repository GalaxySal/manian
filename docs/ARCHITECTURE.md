# Manian architecture

An original open-world action game. Rust is the engine and game. Zig is the Win32 platform layer and the three render backends. Both are linked into one exe: `build.rs` runs `zig build-lib zig/src/root.zig` and links the static library.

## Hard rules

- No panics. Rust: no `unwrap`, `expect`, `panic!`, `unreachable!`, slice indexing (`clippy::indexing_slicing` is denied: use `get`). Zig: no `unreachable`, `@panic`, `.?`, `catch unreachable`, unchecked `@intCast`. Errors return codes or `Option`/`Result`.
- No fake data. No placeholder meshes, dummy values, mock content, or "TODO later" stubs in finished work. Every system is real generation or real logic.
- Minimal comments. Code explains itself. Doc comments only where a contract is not obvious.
- Zero warnings from `cargo clippy --all-targets`. No unused imports: if an import is left, use it or remove the need.
- No third-party crates. Zig code avoids `std` I/O (a C-ABI library has no `std.Io`): use Win32 directly. See `docs/ZIG.md`.
- UI must not look AI-generated or clichéd: no neon gradients, glassmorphism, emoji, or rounded "card" stacks. Think print design: restrained type, real hierarchy, sharp edges.
- Performance from day one: the floor is an iGPU laptop at 720p/30; the dev machine is an i7-2600, Radeon R7 200, 8 GB RAM.

## Layout

```
build.rs              compiles zig/, links it
zig/src/root.zig      every exported C function (mn_*), dispatch to the chosen backend
zig/src/api.zig       shared extern structs and constants (mirrored by src/ffi.rs)
zig/src/win32.zig     shared Win32 declarations
zig/src/platform/     window + raw input (window.zig), XInput, WASAPI audio, GDI glyphs
zig/src/gfx/          backend.zig (vtable, handle pool, error text), d3d9.zig, d3d10.zig, gl33.zig
src/ffi.rs            safe Rust wrappers over mn_*
src/gfx/              vertex formats, shader assembly, renderer
src/math.rs noise.rs  shared math, noise and PRNG
src/physics/          collider cache + broadphase, casts, character controller, raycast-suspension vehicles
src/game/             player, vehicles, cameras, clock and weather (fixed 60 Hz step)
src/app/              game loop, loading screen, chunk uploads, pause menu, dev overlay, --autotest
shaders/              prelude.hlsl, prelude.glsl, and one .hlsl + .glsl pair per program
examples/gfxcheck.rs  backend conformance scene; screenshot goes to target/gfxcheck-<backend>.png
```

## World conventions

- Right-handed, Y up, metres. +X is east, +Z is south. Map cell (cx, cy) covers world x in [cx*CELL, (cx+1)*CELL), z likewise.
- Map: 512 x 512 cells, CELL = 58.59375 m, about 30 x 30 km.
- Front faces are counter-clockwise when seen from outside (after projection, with Y up).
- Projection is D3D style: clip depth 0..1, depth cleared to 1.0, test is LESS_EQUAL. `Mat4::perspective` builds it. Each backend makes this work (GL converts in the prelude).

## Render backend contract (mn_* in zig/src/root.zig)

All backends behave identically; gfxcheck must look the same on all three.

- Handles are u32, 0 means none or failure. On failure the backend writes a message readable by `mn_gfx_error`.
- `mn_gfx_init(pref)`: pref 0 is auto, trying D3D10, then GL 3.3, then D3D9. D3D9 uses D3D9Ex (no device loss). DLLs (d3d9, d3d10/d3d10_1, dxgi, d3dcompiler_47) are loaded with LoadLibrary so a missing one only fails that backend.
- Buffers: kind VERTEX, INDEX16, INDEX32. Static buffers take initial data. Dynamic buffers (`dynamic=1`, data may be null) are updated with `mn_buffer_update`: an update at offset 0 discards (rename), any other offset is no-overwrite. Draws already issued keep their data.
- Textures: RGBA8, R8 (D3D9 uses L8), RGBA16F, R32F. `mips` levels of data tightly packed, mip 0 first, rows top to bottom. Texture row 0 is v = 0.
- Targets: colour texture of the given format plus an optional 24-bit depth buffer. `mn_target_texture` returns a texture handle usable in `mn_bind_texture`. Sampling a target with v = 0 gives the top row of what was rendered, on every backend.
- `mn_begin_pass(target, clear, rgba, depth)`: target 0 is the back buffer. It binds the target, sets the viewport to the full target, disables scissor, and clears.
- `mn_scissor(x, y, w, h)` in pixels from the top-left; w = 0 or h = 0 disables it.
- Programs: `mn_program_create(layout, vs, ps)` takes complete stage sources from `src/gfx/shader.rs`. HLSL backends compile with D3DCompile, entry points `vs_main` / `ps_main`, targets vs_3_0/ps_3_0 (define `MN_SM3`) or vs_4_0/ps_4_0 (define `MN_SM4`). GLSL is `#version 330 core`, entry `main`.
- Constants: `mn_constants(stage, first, count, data)` writes vec4 registers. VS has 224 (`vc`), PS has 64 (`pc`). They persist across draws and program changes until overwritten. SM4 uses cbuffer b0 (VS) and b1 (PS). D3D9 uses c0+. GL uses uniform arrays `vc` / `pc`.
- Textures: 8 slots. HLSL `t#`/`s#` (SM4) or `s#` (SM3). GLSL `uniform sampler2D mn_tex[8]`, unit i = element i. Samplers: LINEAR_WRAP, LINEAR_CLAMP, POINT_CLAMP, ANISO_WRAP (8x, clamped to device max), all with mipmaps when the texture has them.
- `mn_render_state(blend, depth, cull)`: blend OPAQUE / ALPHA (src alpha, 1-src alpha) / ADD (one, one) / PREMUL (one, 1-src alpha). Depth WRITE (test LE + write) / TEST (test LE, no write) / OFF. Cull BACK / NONE / FRONT, given CCW front faces.
- `mn_draw`: indexed triangle lists only. `base_vertex` offsets indices. `instance_buffer` + `instance_count` are needed for LAYOUT_STATIC_INST (stream 1, per-instance step, starting at byte `instance_offset`).
- `mn_screenshot`: called before `mn_frame_end`, it reads the current back buffer as top-down RGBA8. With cap smaller than w*h*4 (or null) it only reports the size and returns an error.
- `mn_frame_end(vsync)` presents.

### Vertex layouts

| layout | stream 0 | stream 1 |
|---|---|---|
| STATIC (0) | pos f32x3, normal u8x4 unorm, uv f32x2, color u8x4 unorm, material u8x4 unorm (32 B) | none |
| STATIC_INST (1) | as STATIC | rows f32x4 x3, tint f32x4 (64 B) |
| SKIN (2) | STATIC + bones u8x4 unorm, weights u8x4 unorm (40 B) | none |
| UI (3) | pos f32x2, uv f32x2, color u8x4 unorm (20 B) | none |

Bone indices arrive normalised, so a shader computes `int(b * 255 + 0.5)`. HLSL semantics and GL attribute locations:

| attribute | HLSL | GL location |
|---|---|---|
| pos | POSITION | 0 |
| normal | NORMAL | 1 |
| uv | TEXCOORD0 | 2 |
| color | COLOR0 | 3 |
| material | TEXCOORD1 | 4 |
| bones | BLENDINDICES | 5 |
| weights | BLENDWEIGHT | 6 |
| inst rows 0..2 | TEXCOORD4..6 | 8, 9, 10 |
| inst tint | TEXCOORD7 | 11 |

### Shader conventions

- A shader file has a common part, then `//@vs`, then `//@ps`. `shader::sources` builds each stage from: version line (GLSL), `#define MN_VS` or `MN_PS`, variant defines, the prelude, the common part, and the stage body. Test variants with `#ifdef` / `defined()` (GLSL rejects undefined macros in `#if`).
- HLSL: `void vs_main(VsIn i, out V2P o, out float4 pos : MN_POSITION)` with the position output last, so the pixel input `V2P` matches it as a prefix on SM4. Pixel: `float4 ps_main(V2P i) : MN_TARGET`.
- GLSL: write `MN_OUT_POS(clip)` instead of assigning gl_Position. It flips Y when rendering into a target (uniform `mn_flip_y`, set by the GL backend) and maps depth to -1..1. The GL backend also flips glFrontFace for targets, so culling and target orientation match D3D.
- Matrices go up as rows: `Mat4::rows()` / `rows3()`. Use `XFORM4(base, v)` / `XFORM3(base, v)`.
- D3D9 half-pixel: the Rust renderer pre-multiplies projections by a translation of (-1/w, +1/h) when the backend is D3D9.
- GLSL prelude maps the HLSL names float2..4, lerp, frac, saturate, rsqrt, atan2, ddx, ddy and `MN_CONST`, so helper functions can be shared between the languages. Avoid matrix types and implicit int/float mixing in shared code.

## Platform contract

- `mn_platform_init` creates the window (DPI aware, raw mouse registered). `mn_poll_events` pumps messages and returns events: CLOSE, RESIZE(w, h), KEY_DOWN(vk, repeat, scan), KEY_UP(vk, 0, scan), CHAR(codepoint), MOUSE_DELTA(dx, dy) (raw, summed per poll), MOUSE_BUTTON(button 0-4, down), WHEEL(delta, 120 per notch), FOCUS(gained), CURSOR(x, y).
- `mn_set_cursor_mode(CAPTURED)` hides and clips the cursor while focused.
- `mn_gamepad_state(i)`: XInput 1.4 (fall back to 9.1.0). Sticks and triggers normalised to -1..1 / 0..1, no deadzone applied. buttons = XInput wButtons.
- `mn_audio_open(cb, user)`: WASAPI shared mode, float32 stereo at the mix rate; `cb` is called on the audio thread with interleaved frames to fill.
- `mn_font_open(face, px, weight)` / `mn_font_glyph`: GDI rasterises system fonts (Bahnschrift, Segoe UI, Georgia, ...) into 8-bit coverage, top-down rows; metrics in pixels; `bearing_y` is from the baseline up to the bitmap top.
