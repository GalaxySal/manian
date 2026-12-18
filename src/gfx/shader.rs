use crate::ffi;

const HLSL_PRELUDE: &str = include_str!("../../shaders/prelude.hlsl");
const GLSL_PRELUDE: &str = include_str!("../../shaders/prelude.glsl");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Hlsl,
    Glsl,
}

pub fn lang_for(backend: u32) -> Lang {
    if backend == ffi::BACKEND_GL33 { Lang::Glsl } else { Lang::Hlsl }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Vs,
    Ps,
}

fn split(src: &str) -> (&str, &str, &str) {
    let vs_at = src.find("//@vs");
    let ps_at = src.find("//@ps");
    match (vs_at, ps_at) {
        (Some(v), Some(p)) if v < p => (src.get(..v).unwrap_or(""), src.get(v..p).unwrap_or(""), src.get(p..).unwrap_or("")),
        (Some(v), Some(p)) => (src.get(..p).unwrap_or(""), src.get(v..).unwrap_or(""), src.get(p..v).unwrap_or("")),
        _ => (src, "", ""),
    }
}

fn assemble(lang: Lang, stage: Stage, lib: &str, src: &str, defines: &[&str]) -> String {
    let (common, vs, ps) = split(src);
    let body = if stage == Stage::Vs { vs } else { ps };
    let mut out = String::with_capacity(src.len() + 4096);
    if lang == Lang::Glsl {
        out.push_str("#version 330 core\n");
    }
    out.push_str(if stage == Stage::Vs { "#define MN_VS 1\n" } else { "#define MN_PS 1\n" });
    for d in defines {
        out.push_str("#define ");
        out.push_str(d);
        out.push_str(" 1\n");
    }
    out.push_str(if lang == Lang::Glsl { GLSL_PRELUDE } else { HLSL_PRELUDE });
    out.push('\n');
    out.push_str(lib);
    out.push('\n');
    out.push_str(common);
    out.push('\n');
    out.push_str(body);
    out
}

/// Builds the vertex and pixel stage sources for one program from a shader file split by `//@vs` and `//@ps`.
pub fn sources(lang: Lang, src: &str, defines: &[&str]) -> (String, String) {
    sources_with(lang, "", src, defines)
}

/// Like `sources`, with a language-neutral library (written against the prelude macros) placed after the prelude.
pub fn sources_with(lang: Lang, lib: &str, src: &str, defines: &[&str]) -> (String, String) {
    (assemble(lang, Stage::Vs, lib, src, defines), assemble(lang, Stage::Ps, lib, src, defines))
}

pub fn create(gfx: &ffi::Gfx, layout: u32, hlsl: &str, glsl: &str, defines: &[&str]) -> Result<u32, String> {
    create_with(gfx, layout, "", hlsl, glsl, defines)
}

pub fn create_with(gfx: &ffi::Gfx, layout: u32, lib: &str, hlsl: &str, glsl: &str, defines: &[&str]) -> Result<u32, String> {
    let lang = lang_for(gfx.backend);
    let src = if lang == Lang::Glsl { glsl } else { hlsl };
    let (vs, ps) = sources_with(lang, lib, src, defines);
    gfx.program_create(layout, &vs, &ps)
}
