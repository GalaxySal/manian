//! Joins the installer and the built files into one program: `pack <file to write>`, run from the project folder.
use shell::pack::{File, seal};
use std::error::Error;
use std::fs;

fn main() -> Result<(), Box<dyn Error>> {
    let out = std::env::args().nth(1).ok_or("file to write expected")?;
    let list = [
        ("target/release/manian.exe", shell::GAME),
        ("tools/shell/target/release/launcher.exe", shell::LAUNCHER),
        ("README.md", "BENIOKU.md"),
        ("docs/MODLAR.md", "MODLAR.md"),
        ("docs/LISANSLAR.md", "LISANSLAR.md"),
    ];
    let mut files = Vec::new();
    for (from, to) in list {
        files.push(File { name: to.into(), data: fs::read(from).map_err(|e| format!("{from}: {e}"))? });
    }
    let whole = seal(&fs::read("tools/shell/target/release/setup.exe")?, &files).ok_or("compression failed")?;
    fs::write(&out, &whole)?;
    println!("{out}: {:.1} MB, unpacked {:.1} MB", whole.len() as f32 / 1e6, files.iter().map(|f| f.data.len()).sum::<usize>() as f32 / 1e6);
    Ok(())
}
