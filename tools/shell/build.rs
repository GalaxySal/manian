use std::{env, error::Error, path::PathBuf, process::Command};

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=../../assets/shell");
    let res = PathBuf::from(env::var("OUT_DIR")?).join("shell.res");
    let done = Command::new("zig").arg("rc").arg("../../assets/shell/shell.rc").arg(&res).status()?;
    if !done.success() {
        return Err("zig rc failed".into());
    }
    println!("cargo:rustc-link-arg-bins={}", res.display());
    println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
    Ok(())
}
