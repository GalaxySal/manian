//! Recorded speech: story lines, radio hosts and the newsreader, packed as 4-bit ADPCM.
use crate::math::*;
use crate::music::Clip;
use crate::ui::tr;
use std::sync::{Arc, OnceLock};

static PACK: &[u8] = include_bytes!("../assets/voices.bin");
/// Samples per second in the pack.
pub const RATE: f32 = 24000.0;
const FRAME: usize = 480;
/// Whoever picks up at the taxi rank, the tow yard or a depot.
pub const DESK: &str = "Santral";
pub const READER: &str = "Haber";
/// A speaker's name for the screen; people without a name are called by what they are.
pub fn shown(who: &str) -> &str {
    match who {
        READER => tr("Haber", "News"),
        "Polis" => tr("Polis", "Police officer"),
        "Taksici" => tr("Taksici", "Taxi driver"),
        "Yabancı" => tr("Yabancı", "Stranger"),
        w => w,
    }
}

/// What each station's host says over the opening of each song.
const HOSTS: [[[&str; 2]; 4]; 4] = [
    [
        ["Körfez FM. Son vapuru kaçıranlara geliyor: Mavi Yaka.", "Körfez FM. This one's for everybody who missed the last ferry."],
        ["Işığı açık bırakan biri hep vardır. Derya Aksu söylüyor.", "Somebody always leaves a light on. Here's Derya Aksu."],
        ["Camları indirin, denizin kokusu gelsin. Yaz Kasedi.", "Windows down, let the sea in. Yaz Kasedi."],
        ["Numarayı sildiniz ama ezberinizde, değil mi? Körfez FM.", "You deleted the number, but you still know it by heart. Körfez FM."],
    ],
    [
        ["Radyo Hisar. Yayladan inenlere selam olsun.", "Radio Hisar. Greetings to everyone coming down from the plateau."],
        ["Veli Tunagöz çalıyor. Köprüden geçen bilir.", "Veli Tunagöz is playing. Those who crossed that bridge will know."],
        ["Harman bitti, yorgunluk kaldı. Hisar Saz Evi.", "The harvest is in, only the tiredness is left. Hisar Saz Evi."],
        ["Mektup bekleyenler için, Zehra Ayaz.", "For those waiting on a letter, Zehra Ayaz."],
    ],
    [
        ["Gece Hattı. Yağmur cama vuruyor, acelemiz yok.", "Night Line. Rain on the window, and we're in no hurry."],
        ["Üçüncü kahvedeyseniz yalnız değilsiniz.", "If you're on your third coffee, you're not alone."],
        ["Son tramvay boş gitti. Nadir Elçin.", "The last tram left empty. Nadir Elçin."],
        ["Fenerin altında duran varsa, bu ona.", "If anyone is standing under the lighthouse, this is for you."],
    ],
    [
        ["Radyo Demir. Vardiya değişti, ses açılsın.", "Radio Demir. Shift's over, turn it up."],
        ["Kırmızı ışıkta bile durmayan bir parça. Kemerler takılı olsun.", "This one doesn't stop at red. Keep your seat belt on."],
        ["Çevre yolu açık. Çelik Hat sizinle.", "The ring road is clear. Çelik Hat is with you."],
        ["Asma katta yer kalmadı. Sinyal çalıyor.", "No room left on the mezzanine. Sinyal is on."],
    ],
];
/// Police bulletins by how serious the search is; the last one is read when the trail goes cold.
pub const ALERTS: [[&str; 2]; 6] = [
    ["Son dakika. Güvenlik güçleri bir şüpheliyi arıyor.", "Breaking news. Officers are looking for a suspect."],
    ["Son dakika. Bir saldırı ihbarı üzerine bölgeye ekip gönderildi.", "Breaking news. Units have been sent after a reported assault."],
    ["Son dakika. Silah sesleri duyuldu, yollar tutuldu.", "Breaking news. Shots have been heard and roads are being blocked."],
    ["Çatışma sürüyor. Bölgede oturanların evden çıkmaması istendi.", "A firefight continues. Residents are asked to stay indoors."],
    ["Bütün birlikler bölgeye yöneldi. Lütfen yollardan uzak durun.", "All units are heading to the area. Please stay off the roads."],
    ["Aranan şüphelinin izi kaybedildi.", "Police have lost track of the suspect."],
];

/// One decoded line.
#[derive(Clone)]
pub struct Take {
    pub pcm: Arc<Vec<f32>>,
    loud: Vec<f32>,
}
impl Take {
    pub fn secs(&self) -> f32 {
        self.pcm.len() as f32 / RATE
    }
    /// How loud the voice is `t` seconds in, 0..1.
    pub fn level(&self, t: f32) -> f32 {
        self.loud.get((t.max(0.0) * RATE) as usize / FRAME).copied().unwrap_or_default()
    }
}

fn key(who: &str, text: &str) -> u64 {
    who.bytes().chain(*b"|").chain(text.bytes()).fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}
fn word(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..)?.first_chunk::<4>().map(|c| u32::from_le_bytes(*c))
}
/// The recording of `text` as spoken by `who`; own recordings in `mods/voices.bin` come first.
pub fn find(who: &str, text: &str) -> Option<Take> {
    static OWN: OnceLock<Vec<u8>> = OnceLock::new();
    let own = OWN.get_or_init(|| std::fs::read("mods/voices.bin").unwrap_or_default());
    let k = key(who, text);
    look(own, k).or_else(|| look(PACK, k))
}
/// The pack is a count, then key, offset and sample count for every line, then the nibbles.
fn look(pack: &[u8], k: u64) -> Option<Take> {
    let count = word(pack, 0)? as usize;
    let at = (0..count).map(|i| 4 + i * 16).find(|at| pack.get(*at..).and_then(|b| b.first_chunk::<8>()).is_some_and(|b| u64::from_le_bytes(*b) == k))?;
    let (from, n) = (word(pack, at + 8)? as usize, word(pack, at + 12)? as usize);
    let pcm = unpack(pack.get(from..from.checked_add(n.div_ceil(2))?)?, n);
    let rms: Vec<f32> = pcm.chunks(FRAME).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect();
    let top = rms.iter().copied().fold(0.01, f32::max);
    Some(Take { pcm: Arc::new(pcm), loud: rms.into_iter().map(|v| (v / top * 1.5).min(1.0)).collect() })
}
/// IMA ADPCM, low nibble first.
fn unpack(b: &[u8], n: usize) -> Vec<f32> {
    const TURN: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];
    let steps: Vec<i32> = std::iter::successors(Some(7.0f64), |s| Some(s * 1.1)).take(89).map(|s| s as i32).collect();
    let (mut now, mut i) = (0i32, 0i32);
    let nibble = |c: i32| {
        let step = steps.at(i as usize);
        let d = (step * ((c & 7) * 2 + 1)) >> 3;
        now = (now + if c & 8 == 0 { d } else { -d }).clamp(-32768, 32767);
        i = (i + TURN.at((c & 7) as usize)).clamp(0, 88);
        now as f32 / 32768.0
    };
    b.iter().flat_map(|v| [i32::from(v & 15), i32::from(v >> 4)]).take(n).map(nibble).collect()
}
/// Lets the station's host talk over the first bars of a finished song.
pub fn announce(song: &mut Clip, station: usize, index: usize) {
    let Some([a, b]) = HOSTS.get(station).and_then(|s| s.get(index)) else { return };
    let host = crate::radio::STATIONS.get(station).map_or("", |s| s.name);
    let Some(t) = find(host, tr(a, b)) else { return };
    let from = 48000;
    let len = t.pcm.len() * 2;
    let mut dip = 1.0f32;
    for (i, s) in Arc::make_mut(song).iter_mut().take(from + len + 24000).enumerate() {
        let on = i + 14400 > from && i < from + len;
        dip += (if on { 0.36 } else { 1.0 } - dip) * 0.0002;
        let k = i.wrapping_sub(from);
        let v = if k < len { (t.pcm.get(k / 2).copied().unwrap_or_default() + t.pcm.get(k.div_ceil(2)).copied().unwrap_or_default()) * 0.5 } else { 0.0 };
        *s = s.map(|x| (f32::from(x) * dip + v * 24000.0).clamp(-32768.0, 32767.0) as i16);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `say` and `news` in the story, every host and every alert has its recording in both languages.
    #[test]
    fn everyone_can_speak() {
        let story = include_str!("../assets/story.mn");
        let mut lines: Vec<(String, String)> = Vec::new();
        for l in story.lines().map(str::trim) {
            let quoted: Vec<&str> = l.split('"').skip(1).step_by(2).collect();
            match quoted.as_slice() {
                [who, a, b] if l.starts_with("say(") => lines.extend([a, b].map(|t| (who.to_string(), t.to_string()))),
                [a, b] if l.starts_with("news(") => lines.extend([a, b].map(|t| (READER.to_string(), t.to_string()))),
                _ => {}
            }
        }
        assert!(lines.len() > 180);
        // Every speaker of the small talks and errands who has been cast.
        for l in [include_str!("../assets/defne.mn"), include_str!("../assets/neighbours.mn"), include_str!("town.rs")].iter().flat_map(|t| t.lines()).map(str::trim) {
            let quoted: Vec<&str> = l.split('"').skip(1).step_by(2).collect();
            if let ([who, a, b], true) = (quoted.as_slice(), l.starts_with("say(")) {
                lines.extend([a, b].map(|t| (who.to_string(), t.to_string())));
            }
        }
        for (s, songs) in crate::radio::STATIONS.iter().zip(HOSTS) {
            lines.extend(songs.iter().flatten().map(|t| (s.name.to_string(), t.to_string())));
        }
        lines.extend(ALERTS.iter().flatten().map(|t| (READER.to_string(), t.to_string())));
        let days = (0..12).map(|i| crate::derby::match_day(i / 2, i % 2 == 0));
        for l in crate::derby::CLERK_LINES.map(|l| l.map(String::from)).into_iter().chain(days) {
            lines.extend(crate::derby::CLERK_NAMES.map(String::from).into_iter().zip(l));
        }
        lines.push((crate::onair::HOST.into(), crate::mike::SHOUT[0].into()));
        for (who, text) in lines {
            let secs = find(&who, &text).map_or(0.0, |t| t.secs());
            let letters = text.chars().count() as f32;
            assert!(secs > 0.25 && secs < 2.5 + letters * 0.16, "{who}: {text} lasts {secs}");
        }
    }
}
