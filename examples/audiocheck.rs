//! Plays a decaying two-partial tone through the WASAPI callback and reports how often callbacks arrive.

use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use manian::ffi::{self, Platform};

const SECONDS: f32 = 1.5;

struct Tone {
    rate: AtomicU32,
    frames: AtomicU64,
    callbacks: AtomicU64,
    largest: AtomicU32,
}

fn sample(t: f32) -> f32 {
    if t >= SECONDS {
        return 0.0;
    }
    let attack = (t / 0.006).min(1.0);
    let env = attack * (-3.2 * t).exp() * (1.0 - t / SECONDS);
    let tau = std::f32::consts::TAU;
    env * (0.32 * (tau * 440.0 * t).sin() + 0.12 * (tau * 880.0 * t).sin() + 0.05 * (tau * 1320.0 * t).sin())
}

extern "C" fn fill(user: *mut c_void, out: *mut f32, frames: u32, channels: u32) {
    // SAFETY: `user` is the Tone in main, which outlives audio_close.
    let tone = unsafe { &*user.cast::<Tone>() };
    let len = frames as usize * channels as usize;
    // SAFETY: WASAPI hands us `frames` interleaved frames of `channels` floats.
    let buf = unsafe { std::slice::from_raw_parts_mut(out, len) };
    let start = tone.frames.fetch_add(u64::from(frames), Ordering::Relaxed);
    tone.callbacks.fetch_add(1, Ordering::Relaxed);
    tone.largest.fetch_max(frames, Ordering::Relaxed);
    let rate = tone.rate.load(Ordering::Relaxed);
    let ch = (channels as usize).max(1);
    for (i, frame) in buf.chunks_exact_mut(ch).enumerate() {
        let v = if rate == 0 { 0.0 } else { sample((start + i as u64) as f32 / rate as f32) };
        frame.fill(v);
    }
}

fn main() {
    let Some(platform) = Platform::open("Manian audiocheck", 320, 240, ffi::WINDOW_WINDOWED) else {
        eprintln!("window failed");
        return;
    };
    let tone = Tone { rate: AtomicU32::new(0), frames: AtomicU64::new(0), callbacks: AtomicU64::new(0), largest: AtomicU32::new(0) };
    let user = std::ptr::from_ref(&tone).cast_mut().cast::<c_void>();
    // SAFETY: `tone` lives until after audio_close below and only uses atomics.
    let Some(info) = (unsafe { platform.audio_open(fill, user) }) else {
        eprintln!("audio open failed");
        return;
    };
    println!("audio: {} Hz, {} channels, period {} frames ({:.2} ms)", info.sample_rate, info.channels, info.period_frames, info.period_frames as f32 * 1000.0 / info.sample_rate.max(1) as f32);
    tone.frames.store(0, Ordering::Relaxed);
    tone.callbacks.store(0, Ordering::Relaxed);
    tone.rate.store(info.sample_rate, Ordering::Relaxed);
    let began = Instant::now();
    std::thread::sleep(Duration::from_millis(1700));
    let elapsed = began.elapsed().as_secs_f32();
    platform.audio_close();
    let callbacks = tone.callbacks.load(Ordering::Relaxed);
    let frames = tone.frames.load(Ordering::Relaxed);
    let expected = elapsed * info.sample_rate as f32 / info.period_frames.max(1) as f32;
    println!("elapsed {elapsed:.3} s: {callbacks} callbacks ({:.1}/s, expected about {:.1}/s), largest {} frames", callbacks as f32 / elapsed, expected / elapsed, tone.largest.load(Ordering::Relaxed));
    println!("frames rendered {frames} = {:.0} frames/s against {} Hz", frames as f32 / elapsed, info.sample_rate);
}
