use crate::Res;
use std::fs;

const PICK: [(&str, &str, f32); 6] = [("pistol", "Walther PPQ/X_31P.wav", 1.5), ("heavy pistol", "1911/A_34P.wav", 1.6), ("smg", "Carl Gustav M45/G_20P.wav", 1.2), ("rifle", "AK-47/C_27P.wav", 1.7), ("carbine", "AR-15/D_24P.wav", 1.6), ("shotgun", "Mossberg/N_26P.wav", 1.9)];
const RATE: f32 = 48000.0;

fn wav(path: &str) -> Res<(Vec<f32>, f32)> {
    let b = fs::read(path)?;
    let u32_at = |i: usize| b.get(i..i + 4).map_or(0, |s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])) as usize;
    let (mut i, mut ch, mut rate, mut bits) = (12, 1usize, 48000usize, 16usize);
    while i + 8 <= b.len() {
        let (id, n) = (&b[i..i + 4], u32_at(i + 4));
        let d = i + 8;
        if id == b"fmt " {
            (ch, rate, bits) = (u32_at(d + 2) & 0xffff, u32_at(d + 4), u32_at(d + 12) >> 16);
        } else if id == b"data" {
            let step = bits / 8;
            let data = &b[d..(d + n).min(b.len())];
            let one = |s: &[u8]| match step {
                2 => i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0,
                3 => (i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8) as f32 / 8_388_608.0,
                _ => i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f32 / 2_147_483_648.0,
            };
            return Ok((data.chunks_exact(step * ch).map(|f| f.chunks_exact(step).map(one).sum::<f32>() / ch as f32).collect(), rate as f32));
        }
        i = d + n + (n & 1);
    }
    Err(format!("{path}: no audio data").into())
}

pub fn bake(dir: &str, dest: &str) -> Res<()> {
    let mut o = Vec::new();
    o.extend((PICK.len() as u32).to_le_bytes());
    for (name, file, secs) in PICK {
        let (s, rate) = wav(&format!("{dir}/{file}"))?;
        let peak = s.iter().fold(0.0f32, |a, v| a.max(v.abs()));
        let start = s.iter().position(|v| v.abs() > peak * 0.22).unwrap_or(0).saturating_sub((rate * 0.002) as usize);
        let k = rate / RATE;
        let n = (secs * RATE) as usize;
        let taps = (k.ceil() as usize).max(1);
        let mut out: Vec<f32> = (0..n).map(|i| {
            let p = start + (i as f32 * k) as usize;
            (0..taps).map(|t| s.get(p + t).copied().unwrap_or(0.0)).sum::<f32>() / taps as f32
        }).collect();
        let top = out.iter().fold(1e-6f32, |a, v| a.max(v.abs()));
        for (i, v) in out.iter_mut().enumerate() {
            let fade = ((n - i) as f32 / (RATE * 0.35)).min(1.0);
            *v = (*v / top * 1.6).tanh() / 1.6f32.tanh() * fade;
        }
        o.extend((n as u32).to_le_bytes());
        out.iter().for_each(|v| o.extend(((v * 32000.0) as i16).to_le_bytes()));
        println!("{name}: {file} rate {rate} start {:.2}s of {:.2}s", start as f32 / rate, s.len() as f32 / rate);
    }
    fs::write(dest, &o)?;
    println!("{dest}: {} bytes", o.len());
    Ok(())
}

/// Packs `lines.txt` (file, speaker and text, tab separated) with its recordings; see `src/voice.rs` for the layout.
pub fn voices(dir: &str, dest: &str) -> Res<()> {
    let list = fs::read_to_string(format!("{dir}/lines.txt"))?;
    let lines: Vec<Vec<&str>> = list.lines().map(|l| l.split('\t').collect()).filter(|l: &Vec<&str>| l.len() == 3).collect();
    let (mut head, mut data) = ((lines.len() as u32).to_le_bytes().to_vec(), Vec::new());
    for l in &lines {
        let (mut s, rate) = wav(&format!("{dir}/{}.wav", l[0]))?;
        if rate != 24000.0 {
            return Err(format!("{}: 24 kHz expected", l[0]).into());
        }
        let frame = 240;
        let rms: Vec<f32> = s.chunks(frame).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect();
        let top = rms.iter().copied().fold(1e-4, f32::max);
        let first = rms.iter().position(|v| *v > top * 0.04).unwrap_or(0).saturating_sub(4);
        let last = rms.iter().rposition(|v| *v > top * 0.03).unwrap_or(rms.len()) + 10;
        s.truncate(last * frame);
        s.drain(..first * frame);
        let voiced: Vec<f32> = rms.iter().copied().filter(|v| *v > top * 0.15).collect();
        let level = (voiced.iter().map(|v| v * v).sum::<f32>() / voiced.len().max(1) as f32).sqrt();
        let gain = 0.17 / level.max(1e-4);
        let n = s.len();
        for (i, v) in s.iter_mut().enumerate() {
            let edge = (i.min(n - i) as f32 / 120.0).min(1.0);
            *v = (*v * gain * edge).tanh();
        }
        let key = l[1].bytes().chain(*b"|").chain(l[2].bytes()).fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
        head.extend(key.to_le_bytes());
        head.extend(((4 + lines.len() * 16 + data.len()) as u32).to_le_bytes());
        head.extend((n as u32).to_le_bytes());
        data.extend(adpcm(&s));
    }
    head.extend(data);
    fs::write(dest, &head)?;
    println!("{dest}: {} lines, {} bytes", lines.len(), head.len());
    Ok(())
}
fn adpcm(s: &[f32]) -> Vec<u8> {
    let steps: Vec<i32> = std::iter::successors(Some(7.0f64), |s| Some(s * 1.1)).take(89).map(|s| s as i32).collect();
    let (mut now, mut i) = (0i32, 0i32);
    let codes: Vec<u8> = s
        .iter()
        .map(|v| {
            let (step, d) = (steps[i as usize], (v * 32000.0) as i32 - now);
            let size = (d.abs() * 4 / step).min(7);
            let move_by = (step * (size * 2 + 1)) >> 3;
            now = (now + if d < 0 { -move_by } else { move_by }).clamp(-32768, 32767);
            i = (i + [-1, -1, -1, -1, 2, 4, 6, 8][size as usize]).clamp(0, 88);
            size as u8 | if d < 0 { 8 } else { 0 }
        })
        .collect();
    codes.chunks(2).map(|c| c[0] | c.get(1).map_or(0, |h| h << 4)).collect()
}
