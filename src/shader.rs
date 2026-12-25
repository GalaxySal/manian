//! One shader source, three dialects: SM3, SM4 and GLSL 330.
use crate::ffi;
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    Sm4,
    Glsl,
    Sm3,
}
impl Dialect {
    pub fn from_backend(id: u32) -> Self {
        match id {
            2 => Self::Glsl,
            3 => Self::Sm3,
            _ => Self::Sm4,
        }
    }
}

const ATTRS: [&[(&str, &str)]; 3] = [
    &[("float3", "a_pos"), ("float4", "a_nrm"), ("float2", "a_uv"), ("float4", "a_col")],
    &[("float3", "a_pos"), ("float4", "a_nrm"), ("float2", "a_uv"), ("float4", "a_col"), ("float4", "a_bone"), ("float4", "a_wgt")],
    &[("float3", "a_pos"), ("float4", "a_nrm"), ("float2", "a_uv"), ("float4", "a_col"), ("float4", "i_r0"), ("float4", "i_r1"), ("float4", "i_r2"), ("float4", "i_tint")],
];

const GLSL: &str = "#version 330 core
#define float2 vec2
#define float3 vec3
#define float4 vec4
#define lerp mix
#define frac fract
#define ddx dFdx
#define ddy dFdy
#define saturate(x) clamp(x,0.0,1.0)
#define TEX(t,uv) texture(t,uv)
#define TEX0(t,uv) textureLod(t,uv,0.0)
#define LOOP
#define BRANCH
#define CRISP 34.0
#define STOP(i) if(float(i)>=pc[9].z) break;
";

pub fn build(source: &str, layout: usize, dialect: Dialect, defines: &[&str]) -> (String, String) {
    let part = |name: &str| source.split("//#").find_map(|s| s.strip_prefix(name)).unwrap_or_default();
    let varyings: Vec<(&str, &str)> = part("vary").lines().filter_map(|l| l.trim().trim_end_matches(';').split_once(' ')).collect();
    let attrs = ATTRS.get(layout).copied().unwrap_or_default();
    let mut defs = String::new();
    for d in defines {
        let _ = writeln!(defs, "#define {d} 1");
    }
    let common = part("common");
    if dialect == Dialect::Glsl {
        let mut vs = format!("{GLSL}{defs}uniform vec4 vc[24];\nuniform vec4 vb[220];\nvec4 o_pos;\n");
        let mut ps = format!("{GLSL}{defs}uniform vec4 pc[52];\nout vec4 o_col;\n");
        for i in 0..8 {
            let _ = writeln!(ps, "uniform sampler2D tex{i};");
        }
        for (i, (t, n)) in attrs.iter().enumerate() {
            let _ = writeln!(vs, "layout(location={i}) in {t} {n};");
        }
        for (t, n) in &varyings {
            let _ = writeln!(vs, "out {t} {n};");
            let _ = writeln!(ps, "in {t} {n};");
        }
        let _ = writeln!(vs, "void main(){{{}\ngl_Position=vec4(o_pos.x,o_pos.y*vc[23].z,o_pos.z*2.0-o_pos.w,o_pos.w);}}", part("vs"));
        let _ = writeln!(ps, "{common}\nvoid main(){{{}\n}}", part("ps"));
        return (vs, ps);
    }
    let sm4 = dialect == Dialect::Sm4;
    let head = if sm4 {
        "#define TEX(t,uv) t.Sample(s_##t,uv)\n#define TEX0(t,uv) t.SampleLevel(s_##t,uv,0)\n#define LOOP\n#define BRANCH [branch]\n#define CRISP 34.0\n#define STOP(i) if(float(i)>=pc[9].z) break;\n"
    } else {
        "#define TEX(t,uv) tex2D(t,uv)\n#define TEX0(t,uv) tex2Dlod(t,float4(uv,0,0))\n#define LOOP [unroll]\n#define BRANCH [branch]\n#define CRISP 11.0\n#define STOP(i)\n"
    };
    let mut vs = format!("{head}{defs}");
    let mut ps = format!("{head}{defs}");
    if sm4 {
        vs += "cbuffer A:register(b0){float4 vc[24];}\ncbuffer B:register(b1){float4 vb[220];}\n";
        ps += "cbuffer P:register(b0){float4 pc[52];}\n";
    } else {
        vs += "float4 vc[24]:register(c0);\nfloat4 vb[220]:register(c24);\n";
        ps += "float4 pc[52]:register(c0);\n";
    }
    for i in 0..8 {
        let _ = if sm4 { writeln!(ps, "Texture2D tex{i}:register(t{i});SamplerState s_tex{i}:register(s{i});") } else { writeln!(ps, "sampler2D tex{i}:register(s{i});") };
    }
    let mut inputs = String::new();
    let mut load = String::new();
    for (i, (t, n)) in attrs.iter().enumerate() {
        let _ = write!(inputs, "{t} {n}:TEXCOORD{i};");
        let _ = write!(load, "{n}=i.{n};");
        let _ = writeln!(vs, "static {t} {n};");
    }
    let (mut link, mut store, mut fetch) = (String::new(), String::new(), String::new());
    for (i, (t, n)) in varyings.iter().enumerate() {
        let _ = write!(link, "{t} {n}:TEXCOORD{i};");
        let _ = write!(store, "o.{n}={n};");
        let _ = write!(fetch, "{n}=i.{n};");
        let _ = writeln!(vs, "static {t} {n};");
        let _ = writeln!(ps, "static {t} {n};");
    }
    let (semantic, target, fix) = if sm4 { ("SV_Position", "SV_Target", "") } else { ("POSITION", "COLOR0", "o_pos.xy+=vc[23].xy*o_pos.w;") };
    let ps_pos = if sm4 { "float4 p:SV_Position;" } else { "" };
    let _ =
        writeln!(vs, "static float4 o_pos;struct I{{{inputs}}};struct O{{{link}float4 p:{semantic};}};\nvoid run(){{{}\n}}\nvoid main(I i,out O o){{{load}run();{fix}{store}o.p=o_pos;}}", part("vs"));
    let _ = writeln!(ps, "static float4 o_col;struct I{{{link}{ps_pos}}};\n{common}\nvoid run(){{{}\n}}\nfloat4 main(I i):{target}{{{fetch}run();return o_col;}}", part("ps"));
    (vs, ps)
}

pub fn mark(parts: &[&[u8]]) -> u64 {
    parts.iter().flat_map(|p| p.iter()).fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}
/// What the graphics layer needs to make a program: Direct3D bytecode, kept on disk between runs, or GLSL text.
pub fn code(name: &str, dialect: Dialect, vs: &str, ps: &str) -> Result<[Vec<u8>; 2], String> {
    if dialect == Dialect::Glsl {
        return Ok([vs, ps].map(|s| s.as_bytes().to_vec()));
    }
    let sm4 = dialect == Dialect::Sm4;
    let path = format!("save/shaders/{}-{name}.bin", if sm4 { "sm4" } else { "sm3" });
    let key = mark(&[vs.as_bytes(), ps.as_bytes()]);
    if let Some(c) = std::fs::read(&path).ok().and_then(|b| unpack(&b, key)) {
        return Ok(c);
    }
    let made = [ffi::compile(sm4, false, vs)?, ffi::compile(sm4, true, ps)?];
    let [v, p] = &made;
    let mut file = key.to_le_bytes().to_vec();
    file.extend(mark(&[v, p]).to_le_bytes());
    file.extend((v.len() as u32).to_le_bytes());
    file.extend(v);
    file.extend(p);
    // Without a writable folder the shaders are simply compiled again next time.
    let _ = std::fs::create_dir_all("save/shaders").and_then(|()| std::fs::write(&path, file));
    Ok(made)
}
fn unpack(b: &[u8], key: u64) -> Option<[Vec<u8>; 2]> {
    let (k, b) = b.split_first_chunk::<8>()?;
    let (sum, b) = b.split_first_chunk::<8>()?;
    let (n, b) = b.split_first_chunk::<4>()?;
    let (v, p) = b.split_at_checked(u32::from_le_bytes(*n) as usize)?;
    (u64::from_le_bytes(*k) == key && u64::from_le_bytes(*sum) == mark(&[v, p])).then(|| [v.to_vec(), p.to_vec()])
}
