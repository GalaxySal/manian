use super::geo::rnd_u;

pub const PORT_CITY: &str = "Selvara";
pub const HILL_CITY: &str = "Drenkale";
pub const IND_CITY: &str = "Demirgrad";
pub const BEACH_TOWN: &str = "Kumsalya";
pub const PRISON: &str = "Karadol Cezaevi";
pub const DAM: &str = "Çatalsu Barajı";
pub const ISLAND: &str = "Martı Adası";
pub const MOUNTAINS: &str = "Drevna Dağları";
pub const PASS: &str = "Vrana Geçidi";
pub const RIVERS: [&str; 3] = ["Selva Çayı", "Akdren Irmağı", "Çatalsu Deresi"];

pub const VILLAGES: [&str; 12] = [
    "Kestanevo", "Zeytinlica", "Taşnica", "Pelinovo", "Bademlica", "Çamdol", "Değirmenik", "Ilıcaova", "Kozarevo", "Sarnıçlı", "Erikovo", "Mersinyaka",
];

pub const PORT_DISTRICTS: [&str; 14] = [
    "Rıhtım", "Eski Çarşı", "Merkez", "Kuleler", "Bulvar", "Yukarı Mahalle", "Çamlıtepe", "Bağlarbaşı", "Yeni Mahalle", "Fenerköy", "Tersane", "Stadyum", "Gülbahçe", "Sırtköy",
];
pub const HILL_DISTRICTS: [&str; 8] = ["Kale", "Eski Mahalle", "Çarşı", "Köprübaşı", "Bayır", "Yenişehir", "Değirmenaltı", "Taşlık"];
pub const IND_DISTRICTS: [&str; 10] = ["Eski Merkez", "İstasyon", "Fabrikalar", "Birinci Konutlar", "İkinci Konutlar", "Üçüncü Konutlar", "Santral", "Sanayi Sitesi", "Çarşı", "Bahçeler"];

const STREET_WORDS: [&str; 48] = [
    "Çınar", "Lale", "Gül", "Menekşe", "Limon", "Ihlamur", "Zeytin", "Martı", "Fener", "Liman", "Rıhtım", "İstasyon", "Değirmen", "Kale", "Çarşı", "Hamam",
    "Mektep", "Bostan", "Bahar", "Yıldız", "Güneş", "Deniz", "Pınar", "Çeşme", "Köprü", "Kavak", "Defne", "Nar", "İncir", "Badem", "Vapur", "Tersane", "Fırın",
    "Bakır", "Demir", "Kömür", "Telgraf", "Sahil", "Kordon", "Tramvay", "Akasya", "Selvi", "Manolya", "Kiraz", "Sarnıç", "Saat Kulesi", "Leylak", "Papatya",
];

pub fn street_name(seed: u32, id: u32, suffix: &str) -> String {
    let w = STREET_WORDS.get(rnd_u(seed, id) as usize % STREET_WORDS.len()).copied().unwrap_or("Çınar");
    format!("{w} {suffix}")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShopKind {
    Bakery,
    Pharmacy,
    Butcher,
    Barber,
    Coffeehouse,
    Restaurant,
    Grocery,
    Greengrocer,
    Stationery,
    Tailor,
    Hairdresser,
    Patisserie,
    Cafe,
    Market,
    Jeweller,
    Florist,
    Hardware,
    Optician,
    Electronics,
    Bank,
    Kebab,
    FishShop,
    Bookshop,
    Shoes,
}

pub const SHOPS: [ShopKind; 24] = [
    ShopKind::Bakery,
    ShopKind::Pharmacy,
    ShopKind::Butcher,
    ShopKind::Barber,
    ShopKind::Coffeehouse,
    ShopKind::Restaurant,
    ShopKind::Grocery,
    ShopKind::Greengrocer,
    ShopKind::Stationery,
    ShopKind::Tailor,
    ShopKind::Hairdresser,
    ShopKind::Patisserie,
    ShopKind::Cafe,
    ShopKind::Market,
    ShopKind::Jeweller,
    ShopKind::Florist,
    ShopKind::Hardware,
    ShopKind::Optician,
    ShopKind::Electronics,
    ShopKind::Bank,
    ShopKind::Kebab,
    ShopKind::FishShop,
    ShopKind::Bookshop,
    ShopKind::Shoes,
];

impl ShopKind {
    fn words(self) -> (&'static str, &'static str) {
        match self {
            ShopKind::Bakery => ("Fırın", "Fırını"),
            ShopKind::Pharmacy => ("Eczane", "Eczanesi"),
            ShopKind::Butcher => ("Kasap", "Kasabı"),
            ShopKind::Barber => ("Berber", "Berberi"),
            ShopKind::Coffeehouse => ("Kahvehane", "Kahvehanesi"),
            ShopKind::Restaurant => ("Lokanta", "Lokantası"),
            ShopKind::Grocery => ("Bakkal", "Bakkalı"),
            ShopKind::Greengrocer => ("Manav", "Manavı"),
            ShopKind::Stationery => ("Kırtasiye", "Kırtasiyesi"),
            ShopKind::Tailor => ("Terzi", "Terzisi"),
            ShopKind::Hairdresser => ("Kuaför", "Kuaförü"),
            ShopKind::Patisserie => ("Pastane", "Pastanesi"),
            ShopKind::Cafe => ("Kafe", "Kafe"),
            ShopKind::Market => ("Market", "Market"),
            ShopKind::Jeweller => ("Kuyumcu", "Kuyumcusu"),
            ShopKind::Florist => ("Çiçekçi", "Çiçekçisi"),
            ShopKind::Hardware => ("Hırdavat", "Hırdavat"),
            ShopKind::Optician => ("Optik", "Optik"),
            ShopKind::Electronics => ("Elektronik", "Elektronik"),
            ShopKind::Bank => ("Bankası", "Bankası"),
            ShopKind::Kebab => ("Kebap Salonu", "Kebap Salonu"),
            ShopKind::FishShop => ("Balıkçı", "Balıkçısı"),
            ShopKind::Bookshop => ("Kitabevi", "Kitabevi"),
            ShopKind::Shoes => ("Ayakkabı", "Ayakkabı"),
        }
    }

    pub fn awning_rgb(self) -> [u8; 3] {
        match self {
            ShopKind::Pharmacy => [190, 40, 50],
            ShopKind::Bakery | ShopKind::Patisserie => [150, 90, 40],
            ShopKind::Butcher => [140, 30, 30],
            ShopKind::Coffeehouse | ShopKind::Cafe => [40, 70, 60],
            ShopKind::Greengrocer | ShopKind::Florist => [60, 110, 50],
            ShopKind::Bank => [30, 50, 90],
            ShopKind::FishShop => [40, 80, 130],
            _ => [120, 110, 95],
        }
    }
}

const PROPER: [&str; 24] = [
    "Yıldız", "Merkez", "Deniz", "Uğur", "Lale", "Hilal", "Kardeşler", "Doğan", "Ege", "Marmara", "Sahil", "Güven", "Bereket", "Lezzet", "Saray", "Vatan", "Umut", "Rumeli",
    "Selvi", "Liman", "Akdeniz", "Kristal", "Nil", "Vesta",
];
const PERSON: [&str; 16] = ["Cemil", "Ahmet", "Hüseyin", "Rıza", "Niko", "Yorgo", "Mehmet", "Sabri", "Dimitri", "Kemal", "Aleko", "Hasan", "Nuri", "Lefter", "İsmail", "Vasil"];
const EURO: [(&str, ShopKind); 8] = [
    ("Café Lumière", ShopKind::Cafe),
    ("Pizzeria Vesta", ShopKind::Restaurant),
    ("Boulangerie Selva", ShopKind::Bakery),
    ("Trattoria Marina", ShopKind::Restaurant),
    ("Bistro Kordon", ShopKind::Cafe),
    ("Libreria Atlas", ShopKind::Bookshop),
    ("Ottica Nova", ShopKind::Optician),
    ("Konditorei Alma", ShopKind::Patisserie),
];

pub fn shop_sign(kind: ShopKind, h: u32) -> String {
    let (base, compound) = kind.words();
    let pick = |list: &[&'static str], k: u32| list.get(rnd_u(h, k) as usize % list.len().max(1)).copied().unwrap_or("");
    if let Some((name, _)) = EURO.iter().find(|(_, k)| *k == kind).filter(|_| h.is_multiple_of(7)) {
        return (*name).to_string();
    }
    match (kind, h % 3) {
        (ShopKind::Bank, _) => format!("{} {}", pick(&PROPER, 1), base),
        (ShopKind::Barber | ShopKind::Tailor | ShopKind::Grocery | ShopKind::Butcher, 0) => format!("{} {}", base, pick(&PERSON, 2)),
        (ShopKind::Cafe | ShopKind::Market | ShopKind::Optician | ShopKind::Electronics | ShopKind::Hardware | ShopKind::Shoes, _) => format!("{} {}", pick(&PROPER, 3), base),
        _ => format!("{} {}", pick(&PROPER, 4), compound),
    }
}
