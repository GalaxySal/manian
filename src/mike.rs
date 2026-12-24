//! What the man at the microphone says about a match, as subtitles.
use crate::league::{CLUBS, player};
use crate::math::*;
use crate::ui::tr;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Talk {
    Start,
    Half,
    Second,
    End,
    Goal,
    Head,
    Save,
    Wide,
    /// Swung in from the side, and headed at goal.
    Cross,
    Nod,
    Corner,
    Foul,
    Yellow,
    Red,
    Offside,
    /// The one who comes on, and the shirt of the one who goes off.
    Change(usize),
    #[default]
    Run,
    Steal,
}
impl Talk {
    /// Nobody talks over a goal with small matters.
    pub fn weight(self) -> u32 {
        match self {
            Self::Run | Self::Steal => 0,
            Self::Cross | Self::Nod | Self::Corner | Self::Foul | Self::Wide | Self::Save | Self::Offside => 1,
            Self::Yellow | Self::Change(_) => 2,
            _ => 3,
        }
    }
}
/// Shouted the moment the ball goes in; who scored comes after it.
pub const SHOUT: [&str; 2] = ["Ve top ağlarda! Gol!", "And it's in the net! Goal!"];
/// `@` stands for the player, `#` for the club and `&` for whoever goes off.
const fn lines(t: Talk) -> &'static [[&'static str; 2]] {
    match t {
        Talk::Start => {
            &[["Hakem düdüğünü çaldı, maç başladı.", "The referee blows and we're under way."], ["İyi akşamlar, top ortada. Başlıyoruz.", "Good evening. The ball is on the spot, and off we go."]]
        }
        Talk::Half => &[
            ["İlk yarı bitti. Çaylar içilsin.", "That's the first half. Time for a glass of tea."],
            ["Devre. Söylenecek çok şey var içeride.", "Half-time. There will be words in the dressing room."],
        ],
        Talk::Second => &[["İkinci yarı başladı.", "The second half begins."], ["Takımlar yer değiştirdi, devam ediyoruz.", "The sides have changed ends. On we go."]],
        Talk::End => &[["Son düdük geldi. Maç bitti.", "There's the final whistle."], ["Bitti! Bizden bu kadar, iyi yolculuklar.", "It's over! That's all from us, travel safely."]],
        Talk::Goal => &[
            ["Gol! @! # tribünü ayakta.", "Goal! @! The # end is on its feet."],
            ["@ vurdu ve ağlar havalandı!", "@ strikes, and the net bulges!"],
            ["Kaleci uzandı, yetişemedi. @!", "The keeper stretched and couldn't reach it. @!"],
        ],
        Talk::Head => &[["@ yükseldi, kafayı vurdu, gol!", "@ rises, heads it, goal!"], ["Havada @ vardı. Kafayla gol!", "@ was there in the air. A headed goal!"]],
        Talk::Save => &[
            ["Kaleci topu aldı.", "The keeper has it."],
            ["Kaleci yerinde. Tehlike geçti.", "The keeper was well placed. Danger over."],
            ["@ denedi, kaleci izin vermedi.", "@ tried, the keeper said no."],
        ],
        Talk::Wide => &[["@ vurdu, top dışarıda.", "@ shoots, and it's out."], ["Az farkla auta.", "Just past the post."], ["@ iyi vuramadı.", "@ didn't catch it well."]],
        Talk::Cross => &[
            ["@ kanattan ortaladı.", "@ swings it in from the wing."],
            ["@ ceza sahasına kesti.", "@ whips it into the box."],
            ["# yine kanattan geliyor, orta geldi.", "# come down the side again, and here's the cross."],
        ],
        Talk::Nod => &[["@ kafayı vurdu!", "@ gets his head to it!"], ["Ortada @ yükseldi, kafa!", "@ rises in the middle and heads it!"]],
        Talk::Corner => &[["# köşe vuruşu kullanacak.", "A corner for #."], ["Son anda kornere çıktı.", "Turned behind at the last moment."]],
        Talk::Foul => &[
            ["Düdük geldi. @ geç kaldı, faul.", "There's the whistle. @ was late, foul."],
            ["Faul. Top # takımında.", "Foul. # will take it."],
            ["Hakem yerinde gördü, serbest vuruş.", "The referee saw it. Free kick."],
        ],
        Talk::Yellow => &[["Sarı kart, @.", "Yellow card, @."], ["@ hakemin defterine yazıldı.", "@ goes into the referee's book."]],
        Talk::Red => &[["Kırmızı kart! @ oyun dışında, # on kişi.", "Red card! @ is off, and # are down to ten."], ["Hakem tereddüt etmedi. @ atıldı.", "The referee didn't hesitate. @ is sent off."]],
        Talk::Offside => &[["Bayrak kalktı, ofsayt.", "The flag is up, offside."], ["@ erken çıktı. Ofsayt.", "@ went too early. Offside."]],
        Talk::Change(_) => &[["Değişiklik: & çıktı, @ girdi.", "A change: & off, @ on."], ["# taze kan arıyor. @ oyunda, & kenarda.", "# want fresh legs. @ is on for &."]],
        Talk::Run => &[
            ["@ topla ilerliyor.", "@ moves forward with it."],
            ["# sabırla pas yapıyor.", "# pass it around patiently."],
            ["@, etrafına bakıyor.", "@, looking around."],
            ["@ hızlandı.", "@ picks up speed."],
            ["Boş alan arıyorlar. Top yine #.", "They're looking for space. # again."],
        ],
        Talk::Steal => &[["@ topu kaptı.", "@ wins the ball."], ["Araya girdi @.", "@ steps in."], ["Top el değiştirdi, # çıkıyor.", "The ball changes hands and # come out."]],
    }
}
pub fn words(t: Talk, club: usize, shirt: usize, roll: u32) -> String {
    let all = lines(t);
    let [a, b] = all.at(roll as usize % all.len());
    let who = |s: usize| player(club, s);
    let off = if let Talk::Change(s) = t { who(s) } else { "" };
    tr(a, b).replace('@', who(shirt)).replace('#', CLUBS.get(club).map_or("", |c| c.name)).replace('&', off)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nothing_is_left_unfilled() {
        use Talk::*;
        for t in [Start, Half, Second, End, Goal, Head, Save, Wide, Cross, Nod, Corner, Foul, Yellow, Red, Offside, Change(4), Run, Steal] {
            for k in 0..lines(t).len() as u32 {
                let s = words(t, 2, 13, k);
                assert!(!s.contains(['@', '#', '&']) && s.len() > 8, "{s}");
            }
        }
    }
}
