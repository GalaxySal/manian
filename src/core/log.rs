use std::fs::{File, OpenOptions};
use std::io::Write;
use std::sync::Mutex;

static SINK: Mutex<Option<File>> = Mutex::new(None);

pub fn init(path: &str) {
    if let Ok(f) = OpenOptions::new().create(true).write(true).truncate(true).open(path)
        && let Ok(mut g) = SINK.lock()
    {
        *g = Some(f);
    }
}

pub fn write(level: &str, msg: &str) {
    let line = format!("[{level}] {msg}\n");
    let _ = std::io::stderr().write_all(line.as_bytes());
    if let Ok(mut g) = SINK.lock()
        && let Some(f) = g.as_mut()
    {
        let _ = f.write_all(line.as_bytes());
    }
}

#[macro_export]
macro_rules! log_info {
    ($($t:tt)*) => { $crate::core::log::write("info", &format!($($t)*)) };
}

#[macro_export]
macro_rules! log_warn {
    ($($t:tt)*) => { $crate::core::log::write("warn", &format!($($t)*)) };
}

#[macro_export]
macro_rules! log_error {
    ($($t:tt)*) => { $crate::core::log::write("error", &format!($($t)*)) };
}
