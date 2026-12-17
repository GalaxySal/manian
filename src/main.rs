mod app;
mod assets;
mod audio;
mod core;
mod ffi;
mod game;
mod gfx;
mod input_map;
mod physics;
mod platform;
mod procgen;
mod render;
mod script;
mod settings;
mod ui;
mod world;

fn main() {
    let args = app::Args::parse();
    let interactive = args.frames.is_none() && args.dump_map.is_none();
    if let Err(e) = app::run(args) {
        log_error!("{e}");
        if interactive {
            platform::message_box(&format!("Manian could not start:\n{e}"));
        }
        std::process::exit(1);
    }
}
