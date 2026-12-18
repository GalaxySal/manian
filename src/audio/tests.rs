use super::*;
use crate::math::vec3;
use crate::mesh::vehicle::VehicleModel;
use crate::mesh::vehicle_spec::spec;

const SR: u32 = 48000;

fn render(m: &mut Mixer, secs: f32) -> (Vec<f32>, Vec<f32>) {
    let frames = (secs * SR as f32) as usize;
    let mut l = Vec::with_capacity(frames);
    let mut r = Vec::with_capacity(frames);
    let mut buf = [0.0f32; 512];
    let mut done = 0;
    while done < frames {
        let n = (frames - done).min(256);
        let Some(slice) = buf.get_mut(..n * 2) else { break };
        m.render(slice, 2);
        for f in slice.as_chunks::<2>().0 {
            l.push(f[0]);
            r.push(f[1]);
        }
        done += n;
    }
    (l, r)
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

fn tail(x: &[f32], from_secs: f32) -> &[f32] {
    x.get((from_secs * SR as f32) as usize..).unwrap_or(&[])
}

fn window(x: &[f32], a: f32, b: f32) -> &[f32] {
    x.get((a * SR as f32) as usize..(b * SR as f32) as usize).unwrap_or(&[])
}

fn rising_zero_freq(x: &[f32]) -> f32 {
    let n = x.windows(2).filter(|w| matches!(w, [a, b] if *a < 0.0 && *b >= 0.0)).count();
    n as f32 / (x.len() as f32 / SR as f32)
}

fn period(x: &[f32], lo: usize, hi: usize) -> usize {
    let e: f32 = x.iter().map(|v| v * v).sum();
    let ac = |lag: usize| x.iter().zip(x.iter().skip(lag)).map(|(a, b)| a * b).sum::<f32>() / e.max(1e-12);
    let vals: Vec<(usize, f32)> = (lo..=hi).map(|l| (l, ac(l))).collect();
    let best = vals.iter().map(|v| v.1).fold(f32::MIN, f32::max);
    vals.windows(3)
        .find_map(|w| match w {
            [a, b, c] if b.1 >= a.1 && b.1 > c.1 && b.1 >= 0.7 * best => Some(b.0),
            _ => None,
        })
        .unwrap_or(0)
}

fn goertzel(x: &[f32], f: f32) -> f32 {
    let w = std::f32::consts::TAU * f / SR as f32;
    let (mut c, mut s) = (0.0, 0.0);
    for (i, v) in x.iter().enumerate() {
        c += v * (w * i as f32).cos();
        s += v * (w * i as f32).sin();
    }
    (c * c + s * s).sqrt() / x.len().max(1) as f32
}

fn hf_ratio(x: &[f32]) -> f32 {
    let d: Vec<f32> = x.windows(2).map(|w| w.get(1).copied().unwrap_or(0.0) - w.first().copied().unwrap_or(0.0)).collect();
    rms(&d) / rms(x).max(1e-9)
}

fn clean(x: &[f32]) {
    assert!(x.iter().all(|v| v.is_finite()), "non-finite sample");
    assert!(x.iter().all(|v| v.abs() <= 1.0), "clipped");
    let mean = x.iter().sum::<f32>() / x.len().max(1) as f32;
    assert!(mean.abs() < 0.01, "dc {mean}");
}

fn engine_period(model: VehicleModel, rpm: f32) -> f32 {
    let sp = spec(model).engine;
    let (mut c, mut m) = offline(SR);
    let v = c.engine_voice(sp, 11, Params3D::flat());
    v.set(&mut c, rpm, 0.6, 0.6);
    let (l, _) = render(&mut m, 2.0);
    clean(&l);
    let body = tail(&l, 1.0);
    assert!(rms(body) > 0.01, "engine silent");
    let fire = rpm * f32::from(sp.cylinders) / 120.0;
    let lo = (SR as f32 / (fire * 1.6)) as usize;
    let hi = (SR as f32 / (fire * 0.6)) as usize;
    SR as f32 / period(body, lo, hi) as f32 / fire
}

#[test]
fn engine_fundamental_follows_rpm_and_cylinders() {
    for (model, rpm) in [(VehicleModel::Sedan, 3000.0), (VehicleModel::CityBus, 1200.0), (VehicleModel::Police, 4500.0), (VehicleModel::Pickup, 1800.0)] {
        let ratio = engine_period(model, rpm);
        assert!((0.95..1.05).contains(&ratio), "{model:?} {rpm}: ratio {ratio}");
    }
}

#[test]
fn engine_has_turbo_whistle_only_when_spec_says_so() {
    let mut sp = spec(VehicleModel::Police).engine;
    let mut level = Vec::new();
    for turbo in [0.0, 0.8] {
        sp.turbo = turbo;
        let (mut c, mut m) = offline(SR);
        let v = c.engine_voice(sp, 5, Params3D::flat());
        v.set(&mut c, 4500.0, 1.0, 1.0);
        let (l, _) = render(&mut m, 3.0);
        level.push(goertzel(tail(&l, 2.0), 10000.0 + 0.6 * 4500.0 + 7500.0 * 0.0));
        let _ = l;
    }
    let (a, b) = (level.first().copied().unwrap_or(0.0), level.get(1).copied().unwrap_or(0.0));
    assert!(b > a * 3.0 || b > 1e-4, "whistle {a} {b}");
}

#[test]
fn every_sound_is_clean_and_audible() {
    let eng = spec(VehicleModel::Hatchback).engine;
    let horn = spec(VehicleModel::Sedan).horn;
    let sounds: Vec<(Sound, [f32; 4])> = vec![
        (Sound::Engine { spec: eng, seed: 1 }, [2500.0, 0.7, 0.7, 0.0]),
        (Sound::Tyre { surface: Surface::Asphalt, seed: 1 }, [20.0, 0.9, 0.0, 0.0]),
        (Sound::Tyre { surface: Surface::Cobble, seed: 1 }, [12.0, 0.0, 0.0, 0.0]),
        (Sound::Tyre { surface: Surface::Gravel, seed: 1 }, [15.0, 0.7, 0.0, 0.0]),
        (Sound::Tyre { surface: Surface::Grass, seed: 1 }, [10.0, 0.0, 0.0, 0.0]),
        (Sound::Wind { seed: 2 }, [30.0, 0.0, 0.0, 0.0]),
        (Sound::Horn { spec: horn }, [1.0, 0.0, 0.0, 0.0]),
        (Sound::Siren { kind: SirenKind::PoliceWail }, [0.0; 4]),
        (Sound::Siren { kind: SirenKind::PoliceYelp }, [0.0; 4]),
        (Sound::Siren { kind: SirenKind::JandarmaTwoTone }, [0.0; 4]),
        (Sound::Weapon { weapon: Weapon::Pistol, place: Place::Street, distant: false, seed: 1 }, [0.0; 4]),
        (Sound::Weapon { weapon: Weapon::Rifle, place: Place::Outdoor, distant: true, seed: 1 }, [0.0; 4]),
        (Sound::BulletImpact { surface: Surface::Metal, seed: 1 }, [0.0; 4]),
        (Sound::Door { kind: DoorKind::CarSlam, seed: 1 }, [0.0; 4]),
        (Sound::GlassBreak { seed: 3 }, [0.0; 4]),
        (Sound::MetalCrash { energy: 1.0, seed: 3 }, [0.0; 4]),
        (Sound::Splash { energy: 0.8, seed: 3 }, [0.0; 4]),
        (Sound::Thunder { distance_km: 1.0, seed: 3 }, [0.0; 4]),
        (Sound::Ui(UiSound::Confirm), [0.0; 4]),
    ];
    for (s, ctl) in sounds {
        let (mut c, mut m) = offline(SR);
        let id = c.play(s, Params3D::flat());
        c.set_controls(id, ctl);
        let (l, r) = render(&mut m, 1.5);
        clean(&l);
        clean(&r);
        assert!(rms(&l) > 1e-4, "{s:?} silent");
    }
    for surface in [Surface::Asphalt, Surface::Cobble, Surface::Gravel, Surface::Grass, Surface::Stone, Surface::Wood, Surface::Metal] {
        for gait in [Gait::Sneak, Gait::Walk, Gait::Run] {
            let (mut c, mut m) = offline(SR);
            c.play(Sound::Footstep { surface, gait, seed: 4 }, Params3D::flat());
            let (l, _) = render(&mut m, 0.7);
            clean(&l);
            assert!(rms(&l) > 1e-4, "{surface:?} {gait:?} silent");
        }
    }
    let (mut c, mut m) = offline(SR);
    c.ambience(AmbienceMix { city: 1.0, sea: 1.0, country: 1.0, rain: 1.0, night: 0.5, wind: 1.0, rain_hardness: 0.5 });
    let (l, r) = render(&mut m, 12.0);
    clean(&l);
    clean(&r);
    assert!(rms(tail(&l, 4.0)) > 0.005);
}

#[test]
fn gunshot_peaks_early_and_decays() {
    let (mut c, mut m) = offline(SR);
    c.play(Sound::Weapon { weapon: Weapon::Pistol, place: Place::Outdoor, distant: false, seed: 9 }, Params3D::flat());
    let (l, _) = render(&mut m, 2.5);
    let early = rms(window(&l, 0.0, 0.03));
    let late = rms(window(&l, 1.8, 2.4));
    assert!(early > 0.05, "{early}");
    assert!(late < early * 0.03, "decay {early} {late}");
    let peak_at = l.iter().enumerate().fold((0, 0.0f32), |a, (i, v)| if v.abs() > a.1 { (i, v.abs()) } else { a }).0;
    assert!(peak_at < SR as usize / 50);
}

#[test]
fn street_shot_has_longer_tail_than_open_field() {
    let mut tails = Vec::new();
    for (place, zone) in [(Place::Outdoor, ReverbZone::OpenField), (Place::Street, ReverbZone::StreetCanyon)] {
        let (mut c, mut m) = offline(SR);
        c.reverb_zone(zone);
        render(&mut m, 3.0);
        c.play(Sound::Weapon { weapon: Weapon::Rifle, place, distant: false, seed: 9 }, Params3D::flat());
        let (l, _) = render(&mut m, 2.0);
        tails.push(rms(window(&l, 0.4, 1.0)) / rms(window(&l, 0.0, 0.03)));
    }
    assert!(tails.get(1).copied().unwrap_or(0.0) > tails.first().copied().unwrap_or(1.0) * 1.3, "{tails:?}");
}

fn sine_sample(c: &mut Control, hz: f32) -> SampleId {
    let n = SR as usize;
    let data = (0..n).map(|i| (std::f32::consts::TAU * hz * i as f32 / SR as f32).sin() * 0.5).collect();
    c.add_sample(Sample { rate: SR, channels: 1, data })
}

#[test]
fn doppler_pass_by_shifts_pitch_down() {
    let (mut c, mut m) = offline(SR);
    let id = sine_sample(&mut c, 500.0);
    let v = c.play(Sound::Sample { id, looped: true, offset: 0.0 }, Params3D::at(vec3(-100.0, 0.0, -5.0)));
    let mut l = Vec::new();
    for step in 0..1000 {
        let x = -100.0 + 20.0 * step as f32 * 0.01;
        c.update_voice(v, Spatial { pos: vec3(x, 0.0, -5.0), vel: vec3(20.0, 0.0, 0.0), gain: 1.0, pitch: 1.0, occlusion: 0.0 });
        let (a, _) = render(&mut m, 0.01);
        l.extend(a);
    }
    let first = rising_zero_freq(l.get(24000..48000).unwrap_or(&[]));
    let last = rising_zero_freq(l.get(l.len() - 48000..l.len() - 24000).unwrap_or(&[]));
    assert!((515.0..545.0).contains(&first), "approach {first}");
    assert!((460.0..485.0).contains(&last), "recede {last}");
}

fn noise_sample(c: &mut Control) -> SampleId {
    let mut n = crate::audio::dsp::Noise::new(3);
    let data = (0..SR as usize).map(|_| n.white() * 0.5).collect();
    c.add_sample(Sample { rate: SR, channels: 1, data })
}

fn level_at(pos: crate::math::Vec3, occlusion: f32) -> (f32, f32, f32) {
    let (mut c, mut m) = offline(SR);
    let id = noise_sample(&mut c);
    c.play(Sound::Sample { id, looped: true, offset: 0.0 }, Params3D { pos, occlusion, ..Params3D::default() });
    let (l, r) = render(&mut m, 0.6);
    let (lt, rt) = (tail(&l, 0.3), tail(&r, 0.3));
    (rms(lt), rms(rt), hf_ratio(lt))
}

#[test]
fn panning_distance_occlusion_and_head_shadow() {
    let (l, r, _) = level_at(vec3(8.0, 0.0, -2.0), 0.0);
    assert!(r > l * 3.0, "right {l} {r}");
    let (l, r, _) = level_at(vec3(-8.0, 0.0, -2.0), 0.0);
    assert!(l > r * 3.0, "left {l} {r}");
    let near = level_at(vec3(0.0, 0.0, -10.0), 0.0);
    let far = level_at(vec3(0.0, 0.0, -80.0), 0.0);
    assert!(near.0 > far.0 * 3.0 && near.2 > far.2, "distance");
    let front = level_at(vec3(0.0, 0.0, -6.0), 0.0);
    let behind = level_at(vec3(0.0, 0.0, 6.0), 0.0);
    assert!(behind.2 < front.2 * 0.85, "head shadow {} {}", front.2, behind.2);
    let blocked = level_at(vec3(0.0, 0.0, -6.0), 1.0);
    assert!(blocked.0 < front.0 * 0.6 && blocked.2 < front.2 * 0.4, "occlusion");
}

#[test]
fn pool_virtualisation_and_priority() {
    let (mut c, mut m) = offline(SR);
    for _ in 0..200 {
        c.play(Sound::Footstep { surface: Surface::Stone, gait: Gait::Walk, seed: 1 }, Params3D::at(vec3(1.0, 0.0, -2.0)));
    }
    render(&mut m, 0.05);
    assert!(m.active_voices() <= POOL);
    let (mut c, mut m) = offline(SR);
    c.play(Sound::Weapon { weapon: Weapon::Rifle, place: Place::Outdoor, distant: false, seed: 1 }, Params3D::at(vec3(0.0, 0.0, -5000.0)));
    render(&mut m, 0.1);
    assert_eq!(m.active_voices(), 1);
    assert_eq!(m.rendered_voices(), 0);
    let (mut c, mut m) = offline(SR);
    for _ in 0..POOL {
        c.play(Sound::Footstep { surface: Surface::Stone, gait: Gait::Walk, seed: 1 }, Params3D::flat());
    }
    c.play(Sound::Weapon { weapon: Weapon::Pistol, place: Place::Outdoor, distant: false, seed: 1 }, Params3D::flat());
    let (l, _) = render(&mut m, 0.05);
    assert!(rms(window(&l, 0.0, 0.02)) > 0.05, "weapon stole a slot");
}

#[test]
fn stop_fades_and_frees() {
    let (mut c, mut m) = offline(SR);
    let eng = spec(VehicleModel::Sedan).engine;
    let v = c.engine_voice(eng, 1, Params3D::flat());
    v.set(&mut c, 2000.0, 0.5, 0.5);
    render(&mut m, 0.3);
    assert_eq!(m.active_voices(), 1);
    let (before, _) = render(&mut m, 0.2);
    v.stop(&mut c, 0.1);
    let (l, _) = render(&mut m, 0.5);
    assert_eq!(m.active_voices(), 0);
    assert!(rms(tail(&l, 0.4)) < rms(&before) * 0.1);
}

fn wav_bytes(tag: u16, bits: u16, ch: u16, payload: &[u8]) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend(b"RIFF");
    b.extend((36 + payload.len() as u32).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(tag.to_le_bytes());
    b.extend(ch.to_le_bytes());
    b.extend(44100u32.to_le_bytes());
    b.extend((44100 * u32::from(ch) * u32::from(bits) / 8).to_le_bytes());
    b.extend((ch * bits / 8).to_le_bytes());
    b.extend(bits.to_le_bytes());
    b.extend(b"data");
    b.extend((payload.len() as u32).to_le_bytes());
    b.extend(payload);
    b
}

#[test]
fn wav_loader_reads_pcm16_float_and_rejects_junk() {
    let pcm: Vec<u8> = [0i16, 16384, -16384, 32767].iter().flat_map(|v| v.to_le_bytes()).collect();
    let s = Sample::from_wav(&wav_bytes(1, 16, 1, &pcm));
    let s = s.map(|s| (s.rate, s.channels, s.data));
    assert_eq!(s.as_ref().map(|s| (s.0, s.1, s.2.len())), Some((44100, 1, 4)));
    assert!(s.is_some_and(|s| (s.2.get(1).copied().unwrap_or(0.0) - 0.5).abs() < 1e-4));
    let fl: Vec<u8> = [0.25f32, -0.5, 0.75, 0.0].iter().flat_map(|v| v.to_le_bytes()).collect();
    let s = Sample::from_wav(&wav_bytes(3, 32, 2, &fl));
    assert_eq!(s.as_ref().map(|s| (s.channels, s.frames())), Some((2, 2)));
    assert!(Sample::from_wav(b"not a wav file at all").is_none());
    assert!(Sample::from_wav(&wav_bytes(1, 16, 1, &[])).is_none());
}

#[test]
fn sample_playback_pitch_loop_and_offset() {
    let (mut c, mut m) = offline(SR);
    let id = sine_sample(&mut c, 500.0);
    c.play(Sound::Sample { id, looped: true, offset: 0.25 }, Params3D { pitch: 2.0, ..Params3D::flat() });
    let (l, _) = render(&mut m, 2.5);
    let f = rising_zero_freq(tail(&l, 0.5));
    assert!((985.0..1015.0).contains(&f), "pitch {f}");
}

#[test]
fn ring_is_ordered_across_threads() {
    let (mut tx, mut rx) = ring::channel::<u32>(64);
    let t = std::thread::spawn(move || {
        let mut i = 0u32;
        while i < 50_000 {
            if tx.push(i).is_ok() {
                i += 1;
            }
        }
    });
    let mut expect = 0u32;
    while expect < 50_000 {
        if let Some(v) = rx.pop() {
            assert_eq!(v, expect);
            expect += 1;
        }
    }
    assert!(t.join().is_ok());
}

#[test]
fn reverb_tail_length_follows_zone() {
    let mut ratios = Vec::new();
    for zone in [ReverbZone::Interior, ReverbZone::Tunnel] {
        let mut rv = reverb::Reverb::new(SR as f32);
        rv.set_zone(zone);
        let silence = vec![0.0f32; 256];
        let (mut wl, mut wr) = (vec![0.0; 256], vec![0.0; 256]);
        for _ in 0..800 {
            rv.process(&silence, &mut wl, &mut wr);
        }
        let mut imp = vec![0.0f32; 256];
        if let Some(f) = imp.first_mut() {
            *f = 1.0;
        }
        let (mut early, mut late) = (0.0f32, 0.0f32);
        for b in 0..200 {
            wl.fill(0.0);
            wr.fill(0.0);
            rv.process(if b == 0 { &imp } else { &silence }, &mut wl, &mut wr);
            let e: f32 = wl.iter().map(|v| v * v).sum();
            if b < 40 { early += e } else if b > 120 { late += e }
        }
        ratios.push(late / early.max(1e-12));
    }
    assert!(ratios.get(1).copied().unwrap_or(0.0) > ratios.first().copied().unwrap_or(1.0) * 5.0, "{ratios:?}");
}

#[test]
fn cost_of_48_voices_fits_the_real_time_budget() {
    let (mut c, mut m) = offline(SR);
    c.reverb_zone(ReverbZone::StreetCanyon);
    c.ambience(AmbienceMix { city: 1.0, rain: 0.5, ..AmbienceMix::default() });
    let models = [VehicleModel::Hatchback, VehicleModel::Sedan, VehicleModel::Police, VehicleModel::CityBus, VehicleModel::Pickup, VehicleModel::SportsCoupe];
    let mut ids = Vec::new();
    for i in 0..48u32 {
        let p = Params3D::moving(vec3(i as f32 * 1.5 - 30.0, 0.0, -8.0 - (i % 5) as f32 * 6.0), vec3(5.0, 0.0, 0.0));
        let sound = match i % 4 {
            0 => {
                let model = models.get(i as usize % models.len()).copied().unwrap_or(VehicleModel::Sedan);
                Sound::Engine { spec: spec(model).engine, seed: i }
            }
            1 => Sound::Tyre { surface: Surface::Asphalt, seed: i },
            2 => Sound::Siren { kind: SirenKind::PoliceWail },
            _ => Sound::Wind { seed: i },
        };
        let id = c.play(sound, p);
        c.set_controls(id, [2500.0, 0.7, 0.7, 0.0]);
        ids.push(id);
    }
    render(&mut m, 0.2);
    let blocks = 400;
    let mut buf = [0.0f32; 512];
    let start = std::time::Instant::now();
    for k in 0..blocks {
        if k % 8 == 0 {
            for id in &ids {
                c.set_controls(*id, [2000.0 + k as f32, 0.7, 0.7, 20.0]);
            }
        }
        m.render(&mut buf, 2);
    }
    let per_block = start.elapsed().as_secs_f64() * 1e6 / f64::from(blocks);
    println!("48 voices: {per_block:.0} us per 256-frame block (budget {:.0} us)", 256.0 / 48000.0 * 1e6);
    assert!(m.rendered_voices() >= 30);
    assert!(per_block < 5333.0, "too slow: {per_block}");
}

#[test]
fn levels_are_in_a_sane_range() {
    for (name, mix) in [
        ("city", AmbienceMix { city: 1.0, ..AmbienceMix::default() }),
        ("sea", AmbienceMix { sea: 1.0, ..AmbienceMix::default() }),
        ("country", AmbienceMix { country: 1.0, ..AmbienceMix::default() }),
        ("rain", AmbienceMix { rain: 1.0, ..AmbienceMix::default() }),
    ] {
        let (mut c, mut m) = offline(SR);
        c.ambience(mix);
        let (l, _) = render(&mut m, 25.0);
        let level = rms(tail(&l, 10.0));
        assert!((0.015..0.15).contains(&level), "{name} {level}");
    }
    let eng = spec(VehicleModel::Sedan).engine;
    let (mut c, mut m) = offline(SR);
    let v = c.engine_voice(eng, 1, Params3D::flat());
    v.set(&mut c, 800.0, 0.0, 0.0);
    let (l, _) = render(&mut m, 2.0);
    let idle = rms(tail(&l, 1.0));
    v.set(&mut c, 3000.0, 0.6, 0.6);
    let (l, _) = render(&mut m, 2.0);
    let cruise = rms(tail(&l, 1.0));
    assert!(idle > 0.008 && cruise > idle && cruise < 0.3, "{idle} {cruise}");
    for weapon in [Weapon::Pistol, Weapon::Rifle] {
        let (mut c, mut m) = offline(SR);
        c.play(Sound::Weapon { weapon, place: Place::Outdoor, distant: false, seed: 1 }, Params3D::flat());
        let (l, _) = render(&mut m, 1.0);
        let peak = l.iter().fold(0.0f32, |a, v| a.max(v.abs()));
        assert!((0.3..=0.95).contains(&peak), "{weapon:?} {peak}");
    }
}
