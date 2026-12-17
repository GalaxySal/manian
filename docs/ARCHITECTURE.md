# Manian architecture and contracts

Manian is an original open-world action game for Windows.
- Rust owns the engine core, simulation and gameplay.
- Zig owns the Win32 platform layer and three render backends: Direct3D 10, OpenGL 3.3 core and Direct3D 9 (SM3).
- The two halves meet through one C ABI. `build.rs` compiles Zig into `manian_zig.lib`, which is linked into `manian.exe`.

This document is binding for everyone working in the repo, human or agent.

## Build, run, verify
```
cargo build                      # debug: Zig ReleaseSafe, Rust opt-level 1
cargo build --release            # release: Zig ReleaseFast, LTO
cargo clippy                     # must report zero errors
cargo run -- --scene smoke --backend d3d10 --frames 90 --capture captures/smoke_d3d10.png
cargo run -- --scene world --pos 0,400,0 --look 0,-35 --frames 150 --capture captures/world.png
cargo run -- --scene game
```
Command-line flags:
- `--backend auto|d3d10|gl33|d3d9`
- `--width N` and `--height N`
- `--fullscreen` or `--windowed`
- `--scene smoke|world|game`
- `--seed N`
- `--pos x,y,z` and `--look yawDeg,pitchDeg`
- `--hour H` (time of day, 0-24)
- `--quality 0..3`
- `--frames N` quits after N frames.
- `--capture file.png` saves the last frame. Captures go in `captures/`, which git ignores.

To verify rendering, open the PNG with the Read tool and look at it. A green build with a black image is not done.

## Code rules (non-negotiable)
- **No panics.** Never use `unwrap`/`expect`/`panic!`/`todo!`/`unimplemented!`/`unreachable!` or slice indexing (`a[i]`, `&a[x..y]`). Clippy denies these through `Cargo.toml` lints. Use `.get()`, `if let`, `let else`, iterators and `checked_*`/`wrapping_*`/`saturating_*` math. Indexing a fixed-size array with a constant in-bounds index is fine. Guard against integer division by zero.
- In Zig, never use `unreachable`, `@panic`, `.?`, `catch unreachable` or `orelse unreachable`. Return `api.ERR_*` codes instead.
- **Minimal comments.** Code must explain itself. Do not write doc-comment essays. Write no comments at all unless one line genuinely clarifies something non-obvious.
- **Clean.** Leave no unused imports, variables or functions. Never add `#[allow(...)]` for unused code or clippy lints. If something is unused, either use it for its purpose or delete it. While the integration is in progress, a module's public API may show dead-code warnings until a consumer exists. That is the only acceptable warning.
- **No new crates.** The project has zero dependencies by design.
- **Current APIs only.** Rust 1.100 (edition 2024) and Zig 0.17.1 are installed. Read `docs/ZIG_0_17_NOTES.md`. For Zig std, grep `C:\Users\Galaxy\.zvm\0.17.1\lib\std`. For COM/Win32/D3D/GL declarations, read the real headers:
  - Windows SDK: `C:\Program Files (x86)\Windows Kits\10\Include\10.0.26100.0\um\`
  - MinGW headers shipped with Zig: `...\.zvm\0.17.1\lib\libc\include\any-windows-any\` (d3d9.h, d3d9types.h, d3d9caps.h, d3d10.h, dxgi.h, d3dcompiler.h, xinput.h, audioclient.h, mmdeviceapi.h, GL/gl.h).
  - Never guess a vtable slot. Count the slots in the header.
- **Performance from day one.**
  - Do not allocate per frame in hot paths. Reuse Vecs.
  - Batch and instance draws, and cull on the CPU.
  - Generate and upload heavy content on background threads (`std::thread` plus `std::sync::mpsc`) and upload GPU data on the main thread.
  - Keep a time budget per frame for uploads.
  - The target is 60 fps at 1080p medium on an AMD R7 200-class GPU with an i7-2600, and playable on weak iGPUs at quality 0.
- **No fake data.** The shipped game must never rely on placeholder stubs, hardcoded dummy values, mock content or dumped data. Every system produces real content: procedurally generated from the seed, or authored game data such as missions and text. Replace a stub with a real implementation. Dev tools like `--dump-map` or `--capture` only visualise what the game generates and never feed it.
- **Original content.** Take no names, logos, likenesses or designs from existing games, brands or car makers. Vehicles may evoke real silhouettes but must be original. Architecture is a European and Turkish mix: stone houses, cumbalı (bay-window) timber houses, apartment blocks, çarşı (bazaar) rows, harbour warehouses. Avoid American clichés such as yellow school buses, US police cruisers and strip malls.
- **UI style.** It must feel designed, not generic. Use restrained typography (Bahnschrift falls back to Segoe UI), a muted palette with one accent, thin rules, real hierarchy and no glassmorphism. Avoid neon gradients, emoji, a centered card stack and "AI dashboard" looks.

## Coordinates and math (`src/core/math.rs`)
- Right-handed and Y-up, in meters. Models face **+Z** (`Quat::forward()`), so a model's **left** side is local **+X**. `Quat::right()` returns local −X, the true right, and `Quat::x_axis()` returns local +X. Yaw rotates about +Y, and positive yaw turns left (counter-clockwise seen from above). Traffic drives on the **right**, so the driver sits at local +X (left side).
- World X and Z run from -15000 to +15000. Sea level is y = 0. The map has 512×512 cells, each `CELL_SIZE` = 58.59 m.
- Matrices are `Mat4`: column-major storage with column vectors (`p' = M * p`).
- `view = Mat4::look_at_rh` and `proj = Mat4::perspective_rh_zo`, with depth range [0, 1] in the D3D convention.
- Use the helpers in `geom.rs` (`Aabb`, `Obb`, `Ray`, `Frustum`) and `rng.rs` (deterministic `Rng`, `hash2`, `perlin2`, `fbm2`, `ridged2`, `worley2`).

## C ABI (`zig/src/api.zig` ⇄ `src/ffi.rs`, keep identical)
Handles are `u32`, and 0 means invalid. Functions return `u32` status (`OK` = 0). Exports are listed in `zig/src/root.zig`.

### Vertex formats
| fmt | layout | bytes |
|---|---|---|
| `VF_STATIC` | pos f32×3, normal u8×4 unorm (n·0.5+0.5), color u8×4 unorm RGBA, uv f32×2, extra u8×4 unorm | 32 |
| `VF_SKINNED` | static + bones u8×4 (indices relative to draw.bone_first) + weights u8×4 unorm | 40 |
| `VF_UI` | pos f32×2 (pixels, top-left origin), uv f32×2, color u8×4 | 20 |

- `extra` = (roughness, metalness, emissive 0..1→0..4, ambient occlusion).
- Vertex color and texture colors are sRGB. Shaders linearise them with `pow(c, 2.2)`.
- Front faces wind **counter-clockwise**. D3D backends must set front-CCW (D3D10 `FrontCounterClockwise = TRUE`; D3D9 `D3DCULL_CW`).
- UV (0,0) is the first texel row of the uploaded data. Texture rows go top to bottom.

### Instances, bones and draws
- `Instance.rows` holds the first 3 rows of the world matrix, so `worldPos.x = dot(rows[0], float4(p, 1))`. Normals use the 3×3 part, renormalised.
- `Instance.tint` is RGBA8 and multiplies albedo.
- `Instance.params` is u8×4:
  - x = emissive boost (0..1 → ×0..8)
  - y = dirt/damage (darken + roughen)
  - z = reserved
  - w = variation seed (subtle hue jitter)
- `Bone.rows` uses the same 3×4 layout. A skinning matrix already includes the world transform. Skinned draws ignore instances.
- `Draw`:
  - `index_count == 0` draws the whole mesh starting at `first_index`.
  - Instanced draws use `instance_first..+instance_count` into the frame's instance array.
  - Skinned draws use `bone_first..+bone_count` (≤ 64) into the frame's bone array.
- `mesh_update` may grow buffers, and dynamic meshes use discard/orphan uploads.

### Textures
- Formats are `TF_RGBA8` and `TF_R8` (fonts and masks).
- `data` holds the whole mip chain tightly packed, `mip_count` levels.
- If an RGBA8 texture arrives with `mip_count == 1` and `filter == 0`, the backend generates mips.
- `wrap`: 0 = repeat, 1 = clamp. `filter`: 0 = trilinear + anisotropic (1/4/8/16 by quality), 1 = point.

### Materials
`MaterialDesc{program, blend, cull (0 back, 1 none), depth_write, textures[4], params0, params1}`. Blend modes:
- `OPAQUE`
- `ALPHA` (premultiplied is not used, standard src-alpha)
- `ADD`
- `CUTOUT` (alpha test at 0.5)

Programs:
- **LIT**
  - albedo = `tex0(uv * params0.xy) * vcolor * tint`, with dielectric **F0 = 0.04** (`F0 = mix(0.04, albedo, metal)`), energy-conserving GGX + Lambert.
  - Lighting:
    - The sun (shadowed) and up to `light_count` point lights, with falloff `(1-(d/r)^2)^2`.
    - Hemispheric ambient mixes `ambient_ground` and `sky_zenith`/`sky_horizon` by normal.y, times AO.
    - Emissive = albedo × extra.z × 4 × (1 + params.x × 8) × `mix(1, night, params0.w)`. With params0.w = 1, the emissive glows only at night, as with lit windows.
  - `params0.z` = clearcoat strength (second GGX lobe with roughness 0.06, which car paint uses).
  - Wetness (`weather.y`) on up-facing surfaces darkens albedo 30 % and cuts roughness 60 %.
  - Height fog is applied last.
- **SKINNED**: LIT with 4-bone skinning. Tint is white.
- **TERRAIN**
  - Splat weights come from vertex color RGBA (normalised). The layers are textures 0..3 (grass, rock, sand, dirt), sampled at `worldPos.xz * params0.x`.
  - Blend each layer with a second sample at ×0.27 scale to kill tiling.
  - Roughness and AO come from `extra`. Wetness applies as in LIT.
- **GLASS**
  - Alpha-blended. Base = `tex0 * vcolor * tint`, alpha = vcolor.a × tint.a.
  - Add a Fresnel-weighted reflection of the procedural sky plus a sun highlight.
  - Night emissive comes from extra.z, as in LIT.
- **WATER**
  - Two scrolling samples of `tex0` (normal map, RG = XY) at `worldPos.xz * params0.x`, at speed `params0.y`.
  - Deep color is `params1.rgb`. Add a Fresnel sky reflection and a sun glint. Alpha is 0.85 + 0.15 Fresnel.
- **FOLIAGE**
  - LIT plus alpha test (`tex0.a < 0.5` discards) and two-sided lighting (flip the normal on back faces).
  - Wind: offset the vertex by `sin(time*1.7 + dot(worldPos, (0.13, 0, 0.11))) * weather.w * params0.z * localHeight`.
- **UNLIT**: `tex0 * vcolor * tint * (1 + params.x * 8)`, with fog. Additive blends fade with fog.
- **UI**
  - VF_UI. Pixel to clip: `x = 2*px/screen.x - 1`, `y = 1 - 2*py/screen.y`.
  - If `params0.x == 1`, the texture is a single-channel font atlas: `color = vcolor` and `alpha *= tex0.r`. Otherwise `color = tex0 * vcolor`.
  - No depth. Drawn on the final backbuffer after post-processing.

### FrameConstants
| field | meaning |
|---|---|
| view, proj, view_proj, inv_view_proj | camera matrices (column-major) |
| shadow_view_proj[2] | two sun cascades |
| camera_pos | xyz, w = time in seconds |
| sun_dir | xyz = direction **towards** the sun, w = intensity |
| sun_color | rgb, w = exposure |
| sky_zenith | rgb, w = cloud cover |
| sky_horizon | rgb, w = night factor 0..1 |
| ambient_ground | rgb |
| fog | rgb, w = density |
| fog_params | x = height falloff, y = start distance, z = near, w = far |
| weather | x = rain, y = wetness, z = cloud cover, w = wind |
| shadow_params | x = cascade0 far, y = cascade1 far, z = shadows enabled (1/0) |
| screen | w, h, 1/w, 1/h (backbuffer pixels) |
| misc | x = fov_y, y = aspect |
| lights[16] | pos_radius (xyz, radius) and color (linear rgb, may exceed 1) |

### Frame flow (immediate mode, fixed order)
```
begin_frame(fc) → set_instances(all) → set_bones(all)
[begin_pass(SHADOW0) draw* begin_pass(SHADOW1) draw*]     // only when shadow_size > 0
begin_pass(OPAQUE) draw*            // into HDR target at render_scale
begin_pass(TRANSPARENT) draw*       // backend draws the procedural sky first (depth == far)
begin_pass(UI) draw*                // backend resolves first: bloom → ACES tonemap(exposure) → gamma → FXAA → upscale to backbuffer
[capture(rgba, cap, &w, &h)]        // RGBA8, top-left origin, backbuffer size
end_frame()                         // present (vsync per config)
```
- Shadow passes render depth to a `shadow_size` map with two cascades (an R32F color target on D3D9).
- Lit, foliage and skinned shaders pick a cascade by view distance against `shadow_params`. They use PCF 2×2, or 3×3 with `GFX_FLAG_SOFT_SHADOWS`, with slope-scaled bias.
- The sky is procedural:
  - horizon→zenith gradient
  - sun disk and Mie halo
  - an fbm cloud layer driven by `cloud cover`
  - stars at night
  - fog-matched horizon
  - a dark ground color below the horizon
- Every backend must produce the same picture. Write the shading math once per backend, following this spec, not your own taste.
- D3D9: handle device loss and Reset (re-create default-pool resources and RTs). Use vs_3_0/ps_3_0 and stream-frequency instancing.
- D3D10: DXGI swap chain, compile HLSL with `D3DCompile` from `d3dcompiler_47.dll` loaded at runtime.
- GL 3.3: WGL_ARB_create_context core profile, VAOs, a std140 UBO for frame constants, `glVertexAttribDivisor` for instances. Remap depth in the vertex shader (`z = 2z - w`). Flip the captures.
- Load `d3d9.dll`, `d3d10.dll`, `dxgi.dll` and `d3dcompiler_47.dll` dynamically, so a missing runtime only makes that backend unavailable.

### Platform exports
- **Window**: `mn_platform_*` (window, input, time, mouse capture, borderless fullscreen).
- **Gamepad**: `mn_gamepad_rumble`. XInput is loaded dynamically, trying `xinput1_4` then `xinput9_1_0`. Sticks are normalised to -1..1 with y up. Triggers run 0..1. `pressed` holds the edge bits since the last poll.
- **Audio**: `mn_audio_open/write/buffered/close`. WASAPI shared mode with float32 interleaved stereo at 48 kHz. It runs its own render thread that drains a lock-free SPSC ring which `write` fills. On underrun it outputs silence.
- **Fonts**: `mn_font_rasterize`. GDI `CreateFontW` + `GetGlyphOutlineW(GGO_GRAY8_BITMAP)`. The glyphs pack into an A8 atlas with 1 px padding. It fills glyph metrics, `line_height` and `ascent`.
- **Plugins**: `mn_dll_open/symbol/close`.

## Rust module map (ownership)
| path | owns |
|---|---|
| `core/` | math, geometry, rng/noise, png, log. Stable; extend only. |
| `ffi.rs`, `gfx.rs`, `platform.rs` | safe wrappers over the C ABI |
| `render.rs` | `Camera`, `FrameEnv`, `RenderList` (instancing, transparency sort, shadow cascades, light selection, pass submission) |
| `assets.rs` | `MatKey` (fixed material vocabulary), `AssetLibrary` (textures, materials, model upload) |
| `procgen/` | `mesh` (MeshData/Model builders), `texture`, `building`, `vehicle`, `human` (skeleton, skinned mesh, procedural animation), `props` |
| `world/` | `Map::generate` (zones, terrain, cities, roads, lots, buildings, props, POIs), `roads`, `stream` (chunk streaming, LOD, batching, night lights) |
| `physics/` | `StaticWorld` (terrain + building/prop colliders in a grid, raycasts, character controller), `vehicle` (raycast-suspension car model, damage, pair collisions) |
| `audio/` | procedural synthesis, voices, 3D mixing, ambience |
| `ui/` | `i18n` (tr/en tables in `assets/lang`), `text` (fonts), `draw` (immediate-mode batcher), `hud`, `minimap`, `menu` |
| `script/` | the Manian script language (lexer, parser, bytecode VM, coroutines), `vfs`, `mods` (mods/ overrides), `plugin` (DLL plugins) |
| `game/` | player, cameras (FPS/TPS), vehicles, traffic, pedestrians, police and jandarma, weapons, missions, economy, save/load, time and weather |
| `app.rs` | `Engine`, CLI args, scenes (`smoke`, `world`, `game`), the main loop |

Public signatures that already exist in the stubs are the contract. Implement them, and you may add to them. Rename or remove one only if every caller is updated in the same change.
