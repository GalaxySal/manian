use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let out = match env::var("OUT_DIR") {
        Ok(v) => PathBuf::from(v),
        Err(_) => return,
    };
    let release = env::var("PROFILE").map(|p| p == "release").unwrap_or(false);
    let mode = if release { "ReleaseFast" } else { "ReleaseSafe" };
    let zig = env::var("ZIG").unwrap_or_else(|_| "zig".to_string());
    let bin = out.join("manian_zig.lib");
    let cache = out.join("zig-cache");
    let status = Command::new(zig)
        .args(["build-lib", "zig/src/root.zig", "-target", "x86_64-windows-msvc", "-O", mode, "-fcompiler-rt", "--name", "manian_zig"])
        .arg(format!("-femit-bin={}", bin.display()))
        .arg("--cache-dir")
        .arg(&cache)
        .status();
    match status {
        Ok(s) if s.success() => {}
        Ok(s) => {
            println!("cargo:warning=zig build-lib failed: {s}");
            std::process::exit(1);
        }
        Err(e) => {
            println!("cargo:warning=zig not found: {e}");
            std::process::exit(1);
        }
    }
    println!("cargo:rerun-if-changed=zig/src");
    println!("cargo:rerun-if-env-changed=ZIG");
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=manian_zig");
    for lib in ["user32", "gdi32", "kernel32", "ole32", "opengl32", "winmm", "shell32"] {
        println!("cargo:rustc-link-lib=dylib={lib}");
    }
    if release {
        println!("cargo:rustc-link-arg-bins=/SUBSYSTEM:WINDOWS");
        println!("cargo:rustc-link-arg-bins=/ENTRY:mainCRTStartup");
    }
}
