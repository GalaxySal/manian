use manian::ffi;

fn main() {
    let Some(platform) = ffi::Platform::open("Manian", 1280, 720, ffi::WINDOW_WINDOWED) else {
        return;
    };
    let (w, h) = platform.window_size();
    let gfx = match ffi::Gfx::init(&platform, ffi::BACKEND_AUTO, w, h, true) {
        Ok(g) => g,
        Err(e) => {
            platform.error_box(&e);
            return;
        }
    };
    let mut events = Vec::new();
    'run: loop {
        platform.poll(&mut events);
        for e in &events {
            match e.kind {
                ffi::EV_CLOSE => break 'run,
                ffi::EV_RESIZE => gfx.resize(e.a.max(1) as u32, e.b.max(1) as u32),
                _ => {}
            }
        }
        if gfx.frame_begin() {
            gfx.begin_pass(0, ffi::CLEAR_COLOR | ffi::CLEAR_DEPTH, [0.06, 0.07, 0.09, 1.0], 1.0);
            gfx.frame_end(true);
        }
    }
}
