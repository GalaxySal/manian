use super::dsp::at;

#[derive(Debug)]
pub struct Sample {
    pub rate: u32,
    pub channels: u8,
    pub data: Vec<f32>,
}

fn u16le(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*b.get(o)?, *b.get(o + 1)?]))
}

fn u32le(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes([*b.get(o)?, *b.get(o + 1)?, *b.get(o + 2)?, *b.get(o + 3)?]))
}

impl Sample {
    pub fn from_f32(rate: u32, channels: u8, data: Vec<f32>) -> Option<Sample> {
        (rate > 0 && (1..=2).contains(&channels) && !data.is_empty()).then_some(Sample { rate, channels, data })
    }

    pub fn from_i16(rate: u32, channels: u8, data: &[i16]) -> Option<Sample> {
        Sample::from_f32(rate, channels, data.iter().map(|&s| f32::from(s) / 32768.0).collect())
    }

    /// PCM 8/16/24/32-bit integer or 32-bit float WAV, mono or stereo.
    pub fn from_wav(bytes: &[u8]) -> Option<Sample> {
        if bytes.get(0..4)? != b"RIFF" || bytes.get(8..12)? != b"WAVE" {
            return None;
        }
        let mut pos = 12usize;
        let mut fmt: Option<(u16, u16, u32, u16)> = None;
        while pos + 8 <= bytes.len() {
            let id = bytes.get(pos..pos + 4)?;
            let size = u32le(bytes, pos + 4)? as usize;
            let body = pos + 8;
            if id == b"fmt " {
                let mut tag = u16le(bytes, body)?;
                let ch = u16le(bytes, body + 2)?;
                let rate = u32le(bytes, body + 4)?;
                let bits = u16le(bytes, body + 14)?;
                if tag == 0xFFFE {
                    tag = u16le(bytes, body + 24)?;
                }
                fmt = Some((tag, ch, rate, bits));
            } else if id == b"data" {
                let (tag, ch, rate, bits) = fmt?;
                let end = (body + size).min(bytes.len());
                let raw = bytes.get(body..end)?;
                let data: Vec<f32> = match (tag, bits) {
                    (1, 8) => raw.iter().map(|&b| (f32::from(b) - 128.0) / 128.0).collect(),
                    (1, 16) => raw.as_chunks::<2>().0.iter().map(|c| f32::from(i16::from_le_bytes(*c)) / 32768.0).collect(),
                    (1, 24) => raw.as_chunks::<3>().0.iter().map(|c| (i32::from_le_bytes([0, c[0], c[1], c[2]]) >> 8) as f32 / 8_388_608.0).collect(),
                    (1, 32) => raw.as_chunks::<4>().0.iter().map(|c| i32::from_le_bytes(*c) as f32 / 2_147_483_648.0).collect(),
                    (3, 32) => raw.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect(),
                    _ => return None,
                };
                let data = data.into_iter().map(|v| if v.is_finite() { v } else { 0.0 }).collect();
                return Sample::from_f32(rate, u8::try_from(ch).ok()?, data);
            }
            pos = body + size + (size & 1);
        }
        None
    }

    pub fn frames(&self) -> usize {
        self.data.len() / usize::from(self.channels.max(1))
    }

    #[inline]
    pub fn frame(&self, index: usize) -> (f32, f32) {
        if self.channels == 2 {
            (at(&self.data, index * 2), at(&self.data, index * 2 + 1))
        } else {
            let v = at(&self.data, index);
            (v, v)
        }
    }
}

pub struct SamplePlayer {
    pub sample: std::sync::Arc<Sample>,
    pub pos: f64,
    pub looped: bool,
}

impl SamplePlayer {
    /// Returns false once a non-looping sample has finished.
    pub fn render(&mut self, rate: f32, pitch: f32, l: &mut [f32], r: &mut [f32]) -> bool {
        let frames = self.sample.frames();
        if frames == 0 {
            return false;
        }
        let step = f64::from(self.sample.rate) / f64::from(rate) * f64::from(pitch);
        for (ol, or) in l.iter_mut().zip(r.iter_mut()) {
            let mut i = self.pos as usize;
            if i >= frames {
                if self.looped {
                    self.pos -= frames as f64;
                    i = self.pos as usize;
                } else {
                    return false;
                }
            }
            let f = (self.pos - i as f64) as f32;
            let mut j = i + 1;
            if j >= frames {
                j = if self.looped { 0 } else { i };
            }
            let (al, ar) = self.sample.frame(i);
            let (bl, br) = self.sample.frame(j);
            *ol = al + (bl - al) * f;
            *or = ar + (br - ar) * f;
            self.pos += step;
        }
        true
    }
}
