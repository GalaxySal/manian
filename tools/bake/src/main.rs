//! Offline asset baker: CC0 body data to clothed, skinned, decimated people; CC0 recordings to trimmed shots; spoken lines to one pack.
mod body;
mod json;
mod reduce;
mod sound;

type Res<T> = Result<T, Box<dyn std::error::Error>>;

fn main() -> Res<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("people") => body::bake("tools/bake/source", "assets/people.bin"),
        Some("shots") => sound::bake(args.get(1).ok_or("folder with extracted recordings expected")?, "assets/shots.bin"),
        Some("voices") => sound::voices(args.get(1).ok_or("folder with recorded lines expected")?, "assets/voices.bin"),
        _ => Err("usage: bake people | bake shots <folder> | bake voices <folder>".into()),
    }
}
