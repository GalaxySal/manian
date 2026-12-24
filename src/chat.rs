//! Short words with people met on the way: pupils, teachers, office people, crews and bathers.
use crate::agents::{Mind, Person};
use crate::city::Use;
use crate::game::Game;
use crate::math::*;
use crate::people::Dress;
use crate::ui::tr;

type Say = [&'static str; 2];
const PUPILS: [Say; 6] = [
    ["Merhaba abi. Zil çalınca içeri giriyoruz.", "Hello. We go in when the bell rings."],
    ["Bugün matematikten yazılı vardı. Kolaydı.", "We had a maths test today. It was easy."],
    ["Annem yabancıyla çok konuşma dedi. İyi günler.", "My mum says not to talk to strangers for long. Have a nice day."],
    ["Topu görürsen bize atar mısın?", "If you see the ball, will you throw it back?"],
    ["Büyüyünce vapur kaptanı olacağım.", "I'm going to be a ferry captain."],
    ["Beslenme saatinde simit vardı.", "We had simit at snack time."],
];
const TEACHERS: [Say; 3] = [
    ["Ders sürüyor, sessiz olursanız seviniriz.", "Class is on. We'd be glad if you kept your voice down."],
    ["Bu sınıf bu yıl okumayı erken söktü.", "This class learned to read early this year."],
    ["Kitaplığa her kitap yakışır.", "Every book finds a place on our shelf."],
];
const CODERS: [Say; 5] = [
    ["Tek satırlık bir düzeltme dediler. Üçüncü günümdeyim.", "They said it was a one-line fix. This is day three."],
    ["Bende çalışıyor. Asıl sorun da bu.", "It works on my machine. That's the whole problem."],
    ["Cuma günü sürüm çıkarmıyoruz. Tecrübeyle sabit.", "We don't release on Fridays. We found out why."],
    ["Hata raporunu yazan kişiye teşekkür ettik, adım adım anlatmış.", "We thanked whoever wrote this bug report. Every step is in there."],
    ["Pil kullanımını ölçüyorum. Telefon bütün gece masada.", "I'm measuring battery use. The phone sits on my desk all night."],
];
const CLERKS: [Say; 6] = [
    ["Bu yazıyı bitireyim, sonra size bakarım.", "Let me finish this letter, then I'll be with you."],
    ["On parmak yazmayı lisede öğrendim. F klavyeden başkasına alışamadım.", "I learned to touch-type at school. I never got used to anything but an F keyboard."],
    ["Klavyeye bakınca yavaşlıyorum. Ekrana bakacaksın.", "I slow down when I look at the keys. Keep your eyes on the screen."],
    ["Ay sonu geldi mi masadan kalkamıyoruz.", "Come the end of the month, we can't leave our desks."],
    ["Çay makinesi koridorda, buyurun alın.", "The tea machine is in the corridor. Help yourself."],
    ["Toplantı yine uzadı. Asıl iş şimdi başlıyor.", "The meeting ran over again. The real work starts now."],
];
const BATHERS: [Say; 4] = [
    ["Su bugün çok güzel, girmeden dönme.", "The water is lovely today. Don't leave without a swim."],
    ["Öğlen güneşinde şemsiyesiz oturulmaz.", "You don't sit out at noon without a parasol."],
    ["Dalgalar öğleden sonra çıkar burada.", "The waves come up in the afternoon here."],
    ["Bir saattir kitabın aynı sayfasındayım.", "I've been on the same page for an hour."],
];

const LOADERS: [Say; 5] = [
    ["Ağırları öne koyarız, kamyonet arkadan savrulmasın.", "Heavy things go at the front, so the back doesn't swing out."],
    ["Kasayı bağlamadan çıkan geri döner. Çoğu da kırık dökükle.", "Whoever leaves without tying down comes back. Usually with breakages."],
    ["Yavaş yavaş. Bel bir tane.", "Slowly does it. You only get one back."],
    ["Bu kamyonetlerin freni yüklüyken geç tutar, mesafe bırak.", "These lorries brake late when they're full. Leave some room."],
    ["Sabahtan beri üçüncü kamyonet.", "Third lorry since this morning."],
];

impl Game {
    fn chatty(&self) -> Option<&Person> {
        let (me, look) = (self.me.pos, heading(self.me.look.x));
        let indoors = self.room.is_some();
        self.people
            .iter()
            .filter(|p| p.alive() && p.inside == indoors && matches!(p.mind, Mind::Act | Mind::Pupil | Mind::Crew | Mind::Warden | Mind::Loader | Mind::Bask | Mind::Bathe) && !p.script)
            .filter(|p| {
                let d = p.pos - me;
                d.xz().len() < 1.9 && d.y.abs() < 1.6 && d.xz().at(0.0).norm().dot(look) > 0.55
            })
            .min_by(|a, b| (a.pos - me).len2().total_cmp(&(b.pos - me).len2()))
    }
    /// Offers a word with whoever is in front; true when it takes the key.
    pub fn chat(&mut self, key: &str, hit: bool) -> bool {
        if self.film.is_some() || self.script.is_some() && self.line.is_some() {
            return false;
        }
        let usage = self.room.as_ref().map(|r| r.building.usage);
        let Some(p) = self.chatty() else { return false };
        let (id, pick) = (p.id, hash(p.id ^ (self.hour * 6.0) as u32));
        if p.mind == Mind::Warden {
            if self.mission_near().is_some() {
                return false;
            }
            let (who, line, fix) = self.duty_line(id, p.dress, pick);
            let ask = if fix { tr("Yardım iste", "Ask for help") } else { tr("Konuş", "Talk") };
            self.prompt = Some(format!("{key}  {ask}: {}", tr(who[0], who[1])));
            if hit {
                if fix {
                    self.roadside_fix();
                }
                self.speak_line(tr(who[0], who[1]).into(), line);
            }
            return true;
        }
        let from = |l: &[Say]| l.get(pick as usize % l.len().max(1)).copied().unwrap_or_default().map(String::from);
        let (who, line) = match (p.dress, p.mind) {
            (Dress::Pupil, _) => (["Öğrenci", "Pupil"], from(&PUPILS)),
            (_, Mind::Loader) => (["Yükçü", "Loader"], from(&LOADERS)),
            (Dress::Tech, _) => (["Teknisyen", "Technician"], self.crew_line(pick)),
            (_, Mind::Bask | Mind::Bathe) => (["Tatilci", "Holidaymaker"], from(&BATHERS)),
            _ if usage == Some(Use::Studio) => (["Yazılımcı", "Developer"], self.desk_line(id, pick).unwrap_or_else(|| from(&CODERS))),
            _ if usage == Some(Use::Office) => (["Büro çalışanı", "Office worker"], from(&CLERKS)),
            _ => (["Öğretmen", "Teacher"], from(&TEACHERS)),
        };
        self.prompt = Some(format!("{key}  {}: {}", tr("Konuş", "Talk"), tr(who[0], who[1])));
        if hit {
            let me = self.me.pos;
            if let Some(p) = self.people.iter_mut().find(|p| p.id == id && matches!(p.mind, Mind::Pupil | Mind::Crew)) {
                p.yaw = yaw_of(me - p.pos);
            }
            self.speak_line(tr(who[0], who[1]).into(), line);
        }
        true
    }
}
