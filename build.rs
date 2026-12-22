use std::{env, error::Error, path::PathBuf, process::Command};

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=zig");
    let out = PathBuf::from(env::var("OUT_DIR")?);
    let lib = out.join("manian_zig.lib");
    let status = Command::new("zig")
        .args(["build-lib", "zig/root.zig", "-target", "x86_64-windows-msvc", "-O", "ReleaseFast"])
        .arg(format!("-femit-bin={}", lib.display()))
        .arg("--cache-dir")
        .arg(out.join("zig-cache"))
        .status()?;
    if !status.success() {
        return Err("zig build-lib failed".into());
    }
    let res = out.join("icon.res");
    println!("cargo:rerun-if-changed=assets/shell");
    if !Command::new("zig").arg("rc").arg("assets/shell/shell.rc").arg(&res).status()?.success() {
        return Err("zig rc failed".into());
    }
    println!("cargo:rustc-link-arg-bins={}", res.display());
    println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=manian_zig");
    for lib in ["user32", "gdi32", "ole32", "kernel32"] {
        println!("cargo:rustc-link-lib={lib}");
    }
    Ok(())
}
