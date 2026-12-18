//! Dev tool: renders the synthesised sounds offline into target/audio/*.wav and plays a short
//! sequence through the device. Pass `--offline` to skip the device.

use manian::audio::{self, AmbienceMix, Audio, Control, DoorKind, Gait, Listener, Mixer, Params3D, Place, ReverbZone, SirenKind, Sound, Spatial, Surface, UiSound, Weapon};
use manian::ffi::{self, Platform};
use manian::math::vec3;
use manian::mesh::vehicle::VehicleModel;
use manian::mesh::vehicle_spec::spec;
use std::path::Path;
use std::time::{Duration, Instant};

const RATE: u32 = 48000;
const STEP: f32 = 0.01;

struct Take {
    control: Control,
    mixer: Mixer,
    left: Vec<f32>,
    right: Vec<f32>,
}

impl Take {
    fn new() -> Take {
        let (control, mixer) = audio::offline(RATE);
        Take { control, mixer, left: Vec::new(), right: Vec::new() }
    }

    fn run(&mut self, secs: f32) {
        let frames = (secs * RATE as f32) as usize;
        let mut buf = [0.0f32; 512];
        let mut done = 0;
        while done < frames {
            let n = (frames - done).min(256);
            if let Some(s) = buf.get_mut(..n * 2) {
                self.mixer.render(s, 2);
                for f in s.as_chunks::<2>().0 {
                    self.left.push(f[0]);
                    self.right.push(f[1]);
                }
            }
            done += n;
        }
    }

    fn save(&self, name: &str) {
        let dir = Path::new("target").join("audio");
        let _ = std::fs::create_dir_all(&dir);
        let mut data = Vec::with_capacity(self.left.len() * 4);
        for (l, r) in self.left.iter().zip(self.right.iter()) {
            for v in [l, r] {
                data.extend(((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
            }
        }
        let mut b = Vec::new();
        b.extend(b"RIFF");
        b.extend((36 + data.len() as u32).to_le_bytes());
        b.extend(b"WAVEfmt ");
        b.extend(16u32.to_le_bytes());
        b.extend(1u16.to_le_bytes());
        b.extend(2u16.to_le_bytes());
        b.extend(RATE.to_le_bytes());
        b.extend((RATE * 4).to_le_bytes());
        b.extend(4u16.to_le_bytes());
        b.extend(16u16.to_le_bytes());
        b.extend(b"data");
        b.extend((data.len() as u32).to_le_bytes());
        b.extend(data);
        let path = dir.join(format!("{name}.wav"));
        match std::fs::write(&path, b) {
            Ok(()) => {
                let peak = self.left.iter().chain(self.right.iter()).fold(0.0f32, |a, v| a.max(v.abs()));
                println!("{} ({:.1} s, peak {peak:.2})", path.display(), self.left.len() as f32 / RATE as f32);
            }
            Err(e) => eprintln!("{}: {e}", path.display()),
        }
    }
}

fn engine_sweep(model: VehicleModel, name: &str) {
    let sp = spec(model);
    let mut t = Take::new();
    let v = t.control.engine_voice(sp.engine, 21, Params3D::at(vec3(0.0, 0.0, -4.0)));
    let top = sp.redline * 0.92;
    let mut rpm = sp.idle_rpm;
    let mut time: f32 = 0.0;
    let mut shifts = [2.7, 4.2, 5.7].into_iter().peekable();
    while time < 10.0 {
        let accelerating = (1.0..7.5).contains(&time);
        let throttle = if accelerating { 1.0 } else if time < 1.0 { 0.05 } else { 0.0 };
        let load = if accelerating { 0.9 } else { 0.1 };
        let slope = if accelerating { (top - sp.idle_rpm) / 6.0 } else { -(top - sp.idle_rpm) / 2.5 };
        rpm = (rpm + slope * STEP).clamp(sp.idle_rpm, top);
        if shifts.peek().is_some_and(|s| time >= *s) {
            shifts.next();
            v.shift(&mut t.control);
            rpm *= 0.72;
        }
        v.set(&mut t.control, rpm, throttle, load);
        t.run(STEP);
        time += STEP;
    }
    t.save(name);
}

fn horn() {
    let mut t = Take::new();
    let id = t.control.horn_voice(spec(VehicleModel::Sedan).horn, Params3D::at(vec3(0.0, 0.0, -6.0)));
    let mut time: f32 = 0.0;
    while time < 4.5 {
        let on = [(0.5, 1.5), (2.0, 2.4), (2.8, 3.8)].iter().any(|(a, b)| time >= *a && time < *b);
        t.control.set_controls(id, [if on { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0]);
        t.run(STEP);
        time += STEP;
    }
    t.save("horn");
}

fn pass_by(kind: SirenKind, name: &str) {
    let mut t = Take::new();
    let speed = 20.0;
    let id = t.control.play(Sound::Siren { kind }, Params3D::at(vec3(-120.0, 0.0, -8.0)));
    let mut x: f32 = -120.0;
    while x < 120.0 {
        t.control.update_voice(id, Spatial { pos: vec3(x, 0.0, -8.0), vel: vec3(speed, 0.0, 0.0), gain: 1.0, pitch: 1.0, occlusion: 0.0 });
        t.run(STEP);
        x += speed * STEP;
    }
    t.save(name);
}

fn shots(zone: ReverbZone, place: Place, name: &str) {
    let mut t = Take::new();
    t.control.reverb_zone(zone);
    t.run(2.5);
    let at = |d: f32| Params3D::at(vec3(d * 0.5, 0.0, -d * 0.87));
    t.control.play(Sound::Weapon { weapon: Weapon::Pistol, place, distant: false, seed: 1 }, at(30.0));
    t.run(2.5);
    t.control.play(Sound::Weapon { weapon: Weapon::Rifle, place, distant: false, seed: 2 }, at(30.0));
    t.run(3.0);
    t.control.play(Sound::Weapon { weapon: Weapon::Rifle, place, distant: true, seed: 3 }, at(600.0));
    t.run(4.0);
    t.control.play(Sound::Weapon { weapon: Weapon::Pistol, place, distant: false, seed: 4 }, at(8.0));
    t.run(2.5);
    t.save(name);
}

fn footsteps(surface: Surface, name: &str) {
    let mut t = Take::new();
    for (gait, gap, count) in [(Gait::Sneak, 0.85, 4), (Gait::Walk, 0.55, 8), (Gait::Run, 0.32, 10)] {
        for i in 0..count {
            let side = if i % 2 == 0 { -0.15 } else { 0.15 };
            t.control.play(Sound::Footstep { surface, gait, seed: i + 1 }, Params3D::at(vec3(side, -1.6, -0.5)));
            t.run(gap);
        }
    }
    t.run(0.5);
    t.save(name);
}

fn ambience(mix: AmbienceMix, name: &str) {
    let mut t = Take::new();
    t.control.ambience(mix);
    t.run(12.0);
    let mut cut = Take::new();
    cut.left = t.left.split_off((2.0 * RATE as f32) as usize);
    cut.right = t.right.split_off((2.0 * RATE as f32) as usize);
    cut.save(name);
}

fn misc() {
    let mut t = Take::new();
    t.control.reverb_zone(ReverbZone::StreetCanyon);
    let p = Params3D::at(vec3(1.5, 0.0, -4.0));
    for s in [
        Sound::Door { kind: DoorKind::Open, seed: 1 },
        Sound::Door { kind: DoorKind::Close, seed: 2 },
        Sound::Door { kind: DoorKind::CarSlam, seed: 3 },
        Sound::GlassBreak { seed: 4 },
        Sound::MetalCrash { energy: 0.3, seed: 5 },
        Sound::MetalCrash { energy: 1.0, seed: 6 },
        Sound::Splash { energy: 0.7, seed: 7 },
        Sound::BulletImpact { surface: Surface::Stone, seed: 8 },
        Sound::BulletImpact { surface: Surface::Metal, seed: 9 },
        Sound::BulletImpact { surface: Surface::Wood, seed: 10 },
        Sound::Thunder { distance_km: 1.5, seed: 11 },
    ] {
        t.control.play(s, p);
        t.run(if matches!(s, Sound::Thunder { .. }) { 9.0 } else { 2.0 });
    }
    for u in [UiSound::Click, UiSound::Confirm, UiSound::Back] {
        t.control.ui(u);
        t.run(0.7);
    }
    t.save("misc");
}

fn tyres() {
    let mut t = Take::new();
    for surface in [Surface::Asphalt, Surface::Cobble, Surface::Gravel, Surface::Grass] {
        let id = t.control.play(Sound::Tyre { surface, seed: 1 }, Params3D::at(vec3(0.0, 0.0, -4.0)));
        let mut time: f32 = 0.0;
        while time < 6.0 {
            let speed = (time * 6.0).min(25.0);
            let slip = if (4.0..5.5).contains(&time) { 1.0 } else { 0.0 };
            t.control.set_controls(id, [speed, slip, 0.0, 0.0]);
            t.run(STEP);
            time += STEP;
        }
        t.control.stop(id, 0.2);
        t.run(0.5);
    }
    t.save("tyres");
}

fn offline() {
    engine_sweep(VehicleModel::Hatchback, "engine_hatchback_3cyl");
    engine_sweep(VehicleModel::SportsCoupe, "engine_sports_turbo");
    engine_sweep(VehicleModel::CityBus, "engine_bus_diesel");
    horn();
    pass_by(SirenKind::PoliceWail, "siren_police_wail_passby");
    pass_by(SirenKind::PoliceYelp, "siren_police_yelp_passby");
    pass_by(SirenKind::JandarmaTwoTone, "siren_jandarma_passby");
    shots(ReverbZone::OpenField, Place::Outdoor, "shots_outdoor");
    shots(ReverbZone::StreetCanyon, Place::Street, "shots_street");
    footsteps(Surface::Asphalt, "steps_asphalt");
    footsteps(Surface::Gravel, "steps_gravel");
    footsteps(Surface::Wood, "steps_wood");
    footsteps(Surface::Grass, "steps_grass");
    tyres();
    misc();
    ambience(AmbienceMix { city: 1.0, ..AmbienceMix::default() }, "ambience_city");
    ambience(AmbienceMix { sea: 1.0, wind: 0.3, ..AmbienceMix::default() }, "ambience_sea");
    ambience(AmbienceMix { country: 1.0, ..AmbienceMix::default() }, "ambience_country_day");
    ambience(AmbienceMix { country: 1.0, night: 1.0, ..AmbienceMix::default() }, "ambience_country_night");
    ambience(AmbienceMix { rain: 1.0, rain_hardness: 0.6, ..AmbienceMix::default() }, "ambience_rain");
}

fn sleep_until(start: Instant, secs: f32) {
    let target = Duration::from_secs_f32(secs);
    if let Some(left) = target.checked_sub(start.elapsed()) {
        std::thread::sleep(left);
    }
}

type Event = (f32, fn(&mut Audio));

fn live() {
    let Some(platform) = Platform::open("Manian audiodemo", 320, 240, ffi::WINDOW_WINDOWED) else {
        eprintln!("window failed");
        return;
    };
    let Some(mut audio) = Audio::start(&platform) else {
        eprintln!("audio open failed");
        return;
    };
    println!("live: {} Hz, {} ch, period {} frames", audio.info.sample_rate, audio.info.channels, audio.info.period_frames);
    audio.set_volumes(audio::Volumes::default());
    audio.listener(Listener::default());
    audio.reverb_zone(ReverbZone::StreetCanyon);
    audio.ambience(AmbienceMix { city: 0.6, ..AmbienceMix::default() });
    let start = Instant::now();
    audio.ui(UiSound::Confirm);
    let sp = spec(VehicleModel::Sedan);
    let car = audio.engine_voice(sp.engine, 3, Params3D::at(vec3(3.0, 0.0, -6.0)));
    let mut next_event = 0;
    loop {
        let t = start.elapsed().as_secs_f32();
        if t > 14.0 {
            break;
        }
        let rpm = sp.idle_rpm + (sp.redline * 0.8 - sp.idle_rpm) * (t / 5.0).min(1.0) * if t < 6.0 { 1.0 } else { (1.0 - (t - 6.0) / 2.0).max(0.0) };
        car.set(&mut audio, rpm, if (0.5..6.0).contains(&t) { 0.9 } else { 0.0 }, 0.7);
        let events: [Event; 4] = [
            (6.5, |a| {
                a.play(Sound::Weapon { weapon: Weapon::Pistol, place: Place::Street, distant: false, seed: 5 }, Params3D::at(vec3(-20.0, 0.0, -30.0)));
            }),
            (8.5, |a| {
                for i in 0..4 {
                    a.play(Sound::Footstep { surface: Surface::Stone, gait: Gait::Walk, seed: i }, Params3D::at(vec3(0.3, -1.6, -1.0)));
                }
            }),
            (9.5, |a| {
                a.play(Sound::Door { kind: DoorKind::CarSlam, seed: 2 }, Params3D::at(vec3(2.0, 0.0, -3.0)));
            }),
            (10.5, |a| {
                a.play(Sound::Siren { kind: SirenKind::JandarmaTwoTone }, Params3D::at(vec3(-40.0, 0.0, -10.0)));
            }),
        ];
        if let Some((_, f)) = events.get(next_event).filter(|(at, _)| t >= *at) {
            f(&mut audio);
            next_event += 1;
        }
        sleep_until(start, t + 0.01);
    }
}

fn main() {
    offline();
    if !std::env::args().any(|a| a == "--offline") {
        live();
    }
}
