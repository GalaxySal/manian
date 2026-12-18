use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let Ok(out) = env::var("OUT_DIR").map(PathBuf::from) else {
        return;
    };
    let release = env::var("PROFILE").is_ok_and(|p| p == "release");
    let mode = if release { "ReleaseFast" } else { "ReleaseSafe" };
    let zig = env::var("ZIG").unwrap_or_else(|_| "zig".to_string());
    let lib = out.join("manian_zig.lib");
    let status = Command::new(zig)
        .args(["build-lib", "zig/src/root.zig", "-target", "x86_64-windows-msvc", "-O", mode, "-fcompiler-rt", "--name", "manian_zig"])
        .arg(format!("-femit-bin={}", lib.display()))
        .arg("--cache-dir")
        .arg(out.join("zig-cache"))
        .status();
    match status {
        Ok(s) if s.success() => {}
        Ok(s) => {
            println!("cargo:warning=zig build-lib failed: {s}");
            std::process::exit(1);
        }
        Err(e) => {
            println!("cargo:warning=zig could not start: {e}");
            std::process::exit(1);
        }
    }
    println!("cargo:rerun-if-changed=zig/src");
    println!("cargo:rerun-if-env-changed=ZIG");
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=manian_zig");
    for l in ["user32", "gdi32", "kernel32", "ole32", "opengl32", "winmm"] {
        println!("cargo:rustc-link-lib=dylib={l}");
    }
    if release {
        println!("cargo:rustc-link-arg-bins=/SUBSYSTEM:WINDOWS");
        println!("cargo:rustc-link-arg-bins=/ENTRY:mainCRTStartup");
    }
}
