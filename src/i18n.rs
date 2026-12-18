use crate::settings::Language;
use std::sync::atomic::{AtomicU8, Ordering};

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set_language(l: Language) {
    CURRENT.store(if l == Language::English { 1 } else { 0 }, Ordering::Relaxed);
}

pub fn language() -> Language {
    if CURRENT.load(Ordering::Relaxed) == 1 { Language::English } else { Language::Turkish }
}

/// (key, Turkish, English)
const TABLE: &[(&str, &str, &str)] = &[
    ("menu.continue", "Devam et", "Continue"),
    ("menu.new_game", "Yeni oyun", "New game"),
    ("menu.load", "Kayıt yükle", "Load game"),
    ("menu.save", "Kaydet", "Save game"),
    ("menu.settings", "Ayarlar", "Settings"),
    ("menu.quit", "Çıkış", "Quit"),
    ("menu.resume", "Oyuna dön", "Resume"),
    ("menu.quit_to_title", "Ana menüye dön", "Quit to title"),
    ("menu.back", "Geri", "Back"),
    ("menu.apply", "Uygula", "Apply"),
    ("menu.restart_needed", "Bu değişiklik yeniden başlatınca geçerli olur.", "This change takes effect after a restart."),
    ("settings.graphics", "Görüntü", "Graphics"),
    ("settings.audio", "Ses", "Audio"),
    ("settings.controls", "Kontroller", "Controls"),
    ("settings.game", "Oyun", "Game"),
    ("settings.renderer", "Çizici", "Renderer"),
    ("settings.resolution", "Çözünürlük", "Resolution"),
    ("settings.window_mode", "Pencere", "Window mode"),
    ("settings.windowed", "Pencereli", "Windowed"),
    ("settings.borderless", "Kenarlıksız tam ekran", "Borderless fullscreen"),
    ("settings.vsync", "Dikey senkron", "V-sync"),
    ("settings.fps_limit", "Kare sınırı", "Frame limit"),
    ("settings.render_scale", "Çizim ölçeği", "Render scale"),
    ("settings.quality", "Kalite", "Quality"),
    ("settings.view_distance", "Görüş mesafesi", "View distance"),
    ("settings.shadows", "Gölgeler", "Shadows"),
    ("settings.fov", "Görüş açısı", "Field of view"),
    ("settings.mouse_sensitivity", "Fare hassasiyeti", "Mouse sensitivity"),
    ("settings.invert_y", "Dikey ekseni ters çevir", "Invert vertical look"),
    ("settings.pad_sensitivity", "Gamepad hassasiyeti", "Gamepad sensitivity"),
    ("settings.vibration", "Titreşim", "Vibration"),
    ("settings.master_volume", "Genel ses", "Master volume"),
    ("settings.music_volume", "Müzik", "Music"),
    ("settings.sfx_volume", "Efektler", "Effects"),
    ("settings.dialogue_volume", "Diyalog", "Dialogue"),
    ("settings.language", "Dil", "Language"),
    ("settings.subtitles", "Altyazılar", "Subtitles"),
    ("settings.first_person", "Varsayılan birinci şahıs", "First person by default"),
    ("settings.hud_scale", "Arayüz ölçeği", "HUD scale"),
    ("settings.rebind_prompt", "Yeni tuşa basın — iptal için Esc", "Press a new key — Esc to cancel"),
    ("quality.low", "Düşük", "Low"),
    ("quality.medium", "Orta", "Medium"),
    ("quality.high", "Yüksek", "High"),
    ("quality.ultra", "Çok yüksek", "Ultra"),
    ("common.on", "Açık", "On"),
    ("common.off", "Kapalı", "Off"),
    ("common.auto", "Otomatik", "Automatic"),
    ("action.move_forward", "İleri", "Forward"),
    ("action.move_back", "Geri", "Back"),
    ("action.move_left", "Sola", "Left"),
    ("action.move_right", "Sağa", "Right"),
    ("action.sprint", "Koş", "Sprint"),
    ("action.jump", "Zıpla", "Jump"),
    ("action.crouch", "Eğil", "Crouch"),
    ("action.interact", "Etkileşim / araca bin", "Interact / enter vehicle"),
    ("action.attack", "Ateş / vur", "Fire / attack"),
    ("action.aim", "Nişan al", "Aim"),
    ("action.reload", "Şarjör değiştir", "Reload"),
    ("action.next_weapon", "Sonraki silah", "Next weapon"),
    ("action.prev_weapon", "Önceki silah", "Previous weapon"),
    ("action.toggle_camera", "Kamera görünümü", "Camera view"),
    ("action.accelerate", "Gaz", "Accelerate"),
    ("action.brake", "Fren / geri", "Brake / reverse"),
    ("action.steer_left", "Direksiyon sola", "Steer left"),
    ("action.steer_right", "Direksiyon sağa", "Steer right"),
    ("action.handbrake", "El freni", "Handbrake"),
    ("action.horn", "Korna", "Horn"),
    ("action.headlights", "Farlar", "Headlights"),
    ("action.look_behind", "Arkaya bak", "Look behind"),
    ("action.next_radio", "Radyo istasyonu", "Radio station"),
    ("action.map", "Harita", "Map"),
    ("action.phone", "Telefon", "Phone"),
    ("action.pause", "Duraklat", "Pause"),
    ("action.confirm", "Onayla", "Confirm"),
    ("action.back", "Geri", "Back"),
    ("action.menu_up", "Menü yukarı", "Menu up"),
    ("action.menu_down", "Menü aşağı", "Menu down"),
    ("action.menu_left", "Menü sol", "Menu left"),
    ("action.menu_right", "Menü sağ", "Menu right"),
    ("hud.wanted", "Aranıyorsun", "Wanted"),
    ("hud.money", "Para", "Money"),
    ("hud.health", "Sağlık", "Health"),
    ("hud.armor", "Zırh", "Armour"),
    ("hud.speed_unit", "km/s", "km/h"),
    ("hud.enter_vehicle", "Araca bin", "Enter vehicle"),
    ("hud.exit_vehicle", "Araçtan in", "Exit vehicle"),
    ("hud.open_door", "Kapıyı aç", "Open door"),
    ("hud.mission_failed", "Görev başarısız", "Mission failed"),
    ("hud.mission_passed", "Görev tamamlandı", "Mission complete"),
    ("hud.wasted", "Ağır yaralandın", "Critically injured"),
    ("hud.busted", "Gözaltına alındın", "Detained"),
    ("hud.saved", "Oyun kaydedildi", "Game saved"),
    ("loading.world", "Bölge hazırlanıyor", "Preparing the region"),
    ("loading.streaming", "Çevre yükleniyor", "Loading the surroundings"),
    ("menu.paused", "Duraklatıldı", "Paused"),
];

pub fn t(key: &str) -> &str {
    let en = CURRENT.load(Ordering::Relaxed) == 1;
    TABLE.iter().find(|(k, _, _)| *k == key).map_or(key, |(_, tr, e)| if en { e } else { tr })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::ACTIONS;

    #[test]
    fn keys_unique_and_actions_covered() {
        for (i, (k, tr, en)) in TABLE.iter().enumerate() {
            assert!(!tr.is_empty() && !en.is_empty());
            assert!(TABLE.iter().skip(i + 1).all(|(o, _, _)| o != k), "duplicate {k}");
        }
        for a in ACTIONS {
            let key = format!("action.{}", a.id());
            assert!(TABLE.iter().any(|(k, _, _)| *k == key), "missing {key}");
        }
    }
}
