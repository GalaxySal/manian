# Manian

Rust ve Zig ile sıfırdan yazılmış, açık dünya aksiyon oyunu. Selim Karaca altı yıl sonra liman kenti Kordelya'ya döner ve kayıp kardeşini arar.

## Çalıştırma

Gerekenler: Windows 10/11, Rust (2024 edition), PATH'te Zig 0.17.

```powershell
cargo run --release
```

Kayıtlar ve ayarlar oyunun çalıştığı klasördeki `save/` içinde durur.

## Kurulum dosyası ve launcher

```powershell
cargo build --release
```

```powershell
cargo build --release --manifest-path tools/shell/Cargo.toml
```

```powershell
tools/shell/target/release/pack.exe target/ManianKurulum.exe
```

`ManianKurulum.exe` tek dosyadır. Varsayılan klasör `%LOCALAPPDATA%\Programs\Manian`; yönetici izni istemez. Yeni sürüm eskisinin üstüne kurulur, kayıtlar kalır. Kaldırıcı yalnızca kurduğu dosyaları siler, kayıtları ancak istenirse siler.

| Seçenek | İş |
|---|---|
| `--silent` | Pencere açmadan kurar (`uninstall.exe` için: kaldırır) |
| `--dir <klasör>` | Kurulacak klasör |
| `--portable` | Kısayol ve program listesi kaydı oluşturmaz |
| `--purge` | Kaldırırken kayıtları da siler |

`launcher.exe` dil, ekran, kalite ve sürücü seçtirir, son kaydı gösterir, oyunu başlatır.

## Kontroller

| Tuş | İş | Tuş | İş |
|---|---|---|---|
| WASD | Yürü / sür | F | Araca bin / in |
| Shift, Space, Ctrl | Koş, zıpla / el freni, çömel | E | Kapı, lamba, musluk, TV, mağaza, görev |
| Sol / sağ fare | Ateş / nişan | R, Q | Şarjör, silah değiştir (basılı tut: silah çarkı) |
| V | Birinci / üçüncü şahıs | M | Harita |
| C | Radyo (basılı tut: radyo çarkı) | J | Taksi işi veya kargo vardiyası |
| H, L | Korna / siren, far | T | Telefon |
| | | Esc | Duraklat |

Suda WASD yüzer, Shift hızlandırır, Ctrl daldırır, Space yükseltir. Dalınca harita altındaki mavi çubuk kalan havayı gösterir.

Telefonda fare imleci gezdirir, sol tık dokunur, sağ tık geri gider, tekerlek kaydırır; ok tuşları ve Enter da çalışır. Telefon açıkken yürünebilir. Çekilen fotoğraflar `save/photos/` içine PNG olarak kaydedilir.

Kargo işi telefondan ya da kamyonet, van veya kamyonda J ile alınır. Firma depodan araç verir; paket kapıya elden taşınır. Hasar ve gecikme ödemeyi ve puanı düşürür.

Evdeki laptopta E ile Lodos masaüstü açılır: dosyalar, tarayıcı, posta, notlar, radyo, harita, ışık stüdyosu, ayarlar ve oyunlar. Klavye, fare, mousepad, kulaklık gibi ışıklı donanım mağaza sitesinden alınır, renkleri Işık Stüdyosu'ndan ayarlanır.

Masaüstünün açık, koyu ve güneşe göre değişen teması ile saydam camı Ayarlar penceresindedir. Tarayıcı Pusula dikey sekmeli bir kenar çubuğu kullanır: Ctrl+T yeni sekme, Ctrl+W kapat, Ctrl+L adres, Ctrl+S kenar çubuğunu gizle, Ctrl+1-3 alan değiştir, bağlantıya sağ tık göz at.

Aile evindeki oyun odasında ayrı bir oyuncu bilgisayarı vardır. Laptopla aynı masaüstünü açar; Kıyı Ligi adlı üç boyutlu yarış oyunu yalnızca onda çalışır ve Tepe ile Liman olmak üzere iki pisti vardır. WASD ya da ok tuşları sürer, C kamerayı değiştirir, R yarışı baştan başlatır. En iyi tur kayda yazılır.

Yeni oyun prologla başlar; Enter veya Space sahneyi geçer.

Laptopun ve telefonun interneti evdeki modemden gelir. Modem E ile açılıp kapanır, abonelik ve hız testi tarayıcıdaki Kıyı Fiber sayfasındadır.

Modemin kendi sayfası tarayıcıda `modem.kiyi` adresindedir ve abonelik bitse de açılır. Ağın durumunu düz cümlelerle söyler; ağ adı ve şifresi, bağlı cihazlar, gece kapatma, ışıklar ve yeniden başlatma oradadır. Fabrika şifresi kolay tahmin edilir: değiştirilmezse komşunun telefonu hattın bir kısmını kullanır.

Masaüstündeki Programlar penceresi programları açar, kapatır, kaldırır, internetten geri kurar ve açılışta başlatır.

Yatakta E ile yatılır: A/D uyku pozisyonunu (yan, sırtüstü, yüzüstü; Defne de aynısına döner), W/S süreyi seçer, R yorganı açar ya da örter (hazirandan eylüle ve sıcak odada kendiliğinden açıktır), E uyutur, Esc kaldırır. Uyuyunca oyun kaydedilir. Uzun süre uyumayan Selim daha çabuk nefessiz kalır.

Telefon ancak prize takılınca ya da arabada şarj olur. Şarj aleti komodinin üstünde ve çalışma masasındadır; E takar, yine E geri alır.

Televizyonda E, Yelken TV'yi açar: canlı kanallar, Vizör videoları, radyolar, hava, telefondaki fotoğraflar ve ayarlar. Yön tuşları gezdirir, E seçer, Esc geri gider, + ve - sesi değiştirir, Q kapatır. Videoda sol/sağ on saniye atlatır, yukarı/aşağı video değiştirir. Vizör'deki filmler oyun motoruyla izlenirken çekilir. Altıncı kanal Körfez Spor, oynanan maçı canlı verir: spiker Vedat Akarsel maç öncesinde, devre arasında ve maç sonunda saha kenarından konuşur, oyunu altyazıyla anlatır. E aynı saatteki diğer maça geçer; maç yokken fikstür, sonuçlar ve puan durumu görünür.

Haritada üç şehir, 14 kasaba ve 26 köy vardır. Aralarında kaleler, antik tiyatrolar, rüzgâr santralleri, vericiler, kamplar, seralar ve mola tesisleri bulunur; hepsinin yolu vardır ve listesi tarayıcıdaki Körfez Rehberi'ndedir.

Nermin anahtarı verince oyun seni eve götürür: kapı ekranda, küçük haritada ve atlasta ev simgesiyle durur. Defne ilk gelişinde kapıda karşılar. Selim'in eşi Defne evde kendi gününü yaşar. E ile konuşulur, sarılınır, birlikte dışarı çıkılır; yanında yürür, arabada yan koltuğa oturur. Telefondan da aranır.

Katlar arasında merdivenden yürüyerek çıkılır; dört ve daha çok katlı binalarda asansör de vardır. Kapısının yanındaki düğmeyle çağrılır, kabine binip E ile kat seçilir; gösterge geçtiği katı yazar.

Evde klima, vantilatör, kombi, çamaşır ve kurutma makinesi, sigorta kutusu ve sayaçlar E ile kullanılır. Harcanan elektrik, gaz ve su faturaya yazılır; borç çok büyürse gaz sayacı mühürlenir. Fatura sayaçtan ya da telefondaki Banka uygulamasından ödenir.

Her kasaba ve köyde bir muhtarlık vardır. Muhtar günde bir iş verir ve satılık ev gösterir. Yemek için kafe ve marketin yanında köfteci ve tatlıcı da vardır.

Her yerleşimde bir Kırlangıç Posta şubesi vardır. Burada iş verilmez; şube Selim'in yükünü alır. Ev faturaları gişede ödenir ya da ödeme talimatı verilir: talimat varken faturalar her pazartesi kendiliğinden ödenir (telefondaki Körfez Bank'tan da açılıp kapanır). Defne'ye kart, Safiye Teyze'ye erzak kolisi gönderilebilir; götürmek gerekmez. Gelen mektuplar aile evinin kapısının içine bırakılır, istediğin zaman okunur. Hiçbirinde süre yoktur.

Tiyatro basamaklarına ve kale surlarına çıkılabilir. Ormanlık yerlerde geyik, geceleri tilki görülür; çömelerek yaklaşan onları daha geç ürkütür.

Okullar hafta içi açıktır: çocuklar sabah yürüyerek gelir, teneffüste bahçeye çıkar, öğleden sonra evlerine döner. Okula silahla girilmez; ders saatleri dışında ve polis ararken kapı kapalıdır. Danışmadan iş alınır, kütüphaneye kitap bağışlanır.

Üç şehrin her birinin dışında bir stadyum vardır; Körfez Ligi'nin altı takımı bu üç sahayı paylaşır. Maçlar çarşamba 20.00'de ve cumartesi 17.00'de oynanır: gişeden bilet alınır, tribünden canlı izlenir, atılan goller skor tabelasında, gazetede ve telefonda aynıdır. Maçta faul, sarı ve kırmızı kart, ofsayt ve oyuncu değişikliği vardır. Her takımın kendi oyunu vardır: kısa pas, kanattan orta, kontra atak, uzun top, önde baskı, çalım ve uzaktan şut. Devre arasında, ikinci yarının içinde ve maç sonunda ortalar dahil on dört satırlık istatistik çıkar. Anlatım tribünde yoktur, yalnızca televizyondadır. Fikstür ve puan durumu laptopta `korfezligi.kiyi` adresindedir; oradan bir takım tutulursa maç günleri haber gelir. Maç olmayan günlerde stadyum açıktır ve ortadaki topla şut çekilir. Gişedeki biletçi 09.00-19.00 arasında ve maç boyunca yerindedir, takım formalarını da satar.

Otobüsler semtler ve stadyumlar arasında numaralı hatlarda çalışır. Duraklar küçük haritada, atlasta ve telefon ile laptop haritasında otobüs simgesiyle durur. Durakta beklenince gelen hat ve süresi üstte yazar. Otobüs ön kapısını durağın önüne getirir, önce inenler iner; durağın içindeyken E ile binilir (kişi başı ₺15), yanından binilmez. Bekleyen başka yolcular da biner. İçeride E sonraki durakta indirir, Boşluk son durağa kadar uyuklatır. 01.00-05.30 arasında sefer yoktur; polis ararken şoför kapıyı açmaz.

Lodos Yazılım'ın ofislerinde geliştiriciler hafta içi çalışır. Laptop, modem, telefon ve televizyon için çıkardıkları sürümler laptopta Ayarlar > Güncellemeler'den yüklenir ve cihazı gerçekten iyileştirir. Turuncu yelekli saha ekipleri sokaktaki dolapları günceller; aynı iş ofisten alınabilir, dolabın başında E basılı tutulur.

Çay köşesinde E ile çay veya kahve pişirilir, hazır olunca yine E ile doldurulur. Ayakta sol tık, otururken E veya sol tık bir yudum aldırır; koltuktan F ile kalkılır.

Çiftliklerin yerini tarayıcıdaki Toprak Birliği sayfası gösterir. Kâhyayla konuşup hasatta çalışılır: ekin orakla ya da ambarın önündeki traktörle biçilir, ücret biçilen sıraya göre ödenir.

Çiftlik ağılında inekler sağılır, kümesten yumurta toplanır (ikisi de günde bir kez), koyun, buzağı ve köpek sevilir. Sevilen köpek bir süre peşinden gelir.

Bisiklet ve motosiklette W hızlandırır, Shift bisiklette daha sert pedal çevirir. Sert çarpma sürücüyü düşürür.

Berberde on saç kesimi, sekiz sakal biçimi ve dokuz boya vardır. Saç ve sakal oyun günleriyle uzar; kısa saça uzun model ancak ek ücretle yapılır. Kıyafet terzide alınır, evdeki gardıropta değiştirilir. Kimse görmezken görünüş değiştirmek üç yıldıza kadar aranmayı siler.

Telefoncuda yeni telefon, kılıf, hızlı şarj aleti ve taşınabilir şarj; bilgisayarcıda hızlı disk, ağ kartı, ağ güçlendirici ve ışıklı donanım satılır. Hepsinin etkisi vardır; ikisi de telefondaki haritada listelidir.

Sokaktaki kediler E ile sevilir.

Bütün tuşlar ayarlardan değişir; XInput gamepad desteklenir.

Menüdeki Grafik sayfasında kalite düzeyi, çözünürlük ölçeği, gölge, doku, kenar yumuşatma, görüş mesafesi, kalabalık ve sürücü seçilir.

## Yapı

| Yer | İçerik |
|---|---|
| `src/` | Oyun ve motor: dünya üretimi, tile akışı, fizik, trafik, polis, iç mekânlar, ses sentezi, arayüz |
| `zig/` | Pencere, giriş, WASAPI ve üç grafik sürücüsü (Direct3D 10, OpenGL 3.3, Direct3D 9) |
| `shaders/` | Tek kaynak; açılışta üç dile çevrilir |
| `assets/story.mn` | Hikâye, oyunun kendi betik dilinde |
| `src/film.rs` | Prologun kameraları, oyuncu yerleşimi ve yazıları |
| `src/farm.rs`, `src/tractor.rs` | Tarlalar, işçiler, hasat işi ve traktör |
| `src/stock.rs`, `src/fauna.rs`, `src/wild.rs` | Çiftlik hayvanları; sokaktaki kediler ve güvercinler; geyik ve tilki |
| `src/spouse.rs`, `assets/defne.mn` | Defne'nin günü ve konuşmaları |
| `src/interior.rs`, `src/stairs.rs` | Odalar ve eşyaları; merdivenler ve asansörler |
| `src/utility.rs` | Evin ısınması, elektriği, gazı, suyu, faturası ve çamaşırı |
| `src/town.rs`, `src/shore.rs`, `src/flag.rs` | Muhtarlıklar ve işleri; plajdakiler; bayraklar |
| `src/mail.rs` | Posta şubeleri, ödeme talimatı, kart, koli ve mektuplar |
| `src/league.rs`, `src/arena.rs`, `src/derby.rs` | Lig, fikstür, kadrolar ve oyun tarzları; stadyumlar ve seyirciler; canlı maç, gişe ve skor |
| `src/tally.rs`, `src/mike.rs`, `src/onair.rs` | Maç istatistikleri; anlatım metinleri; canlı yayın ve spiker |
| `src/bus.rs` | Otobüs hatları, duraklar ve yolculuk |
| `src/school.rs`, `src/rollout.rs`, `src/chat.rs` | Okullar; yazılım sürümleri, ofisler ve saha ekipleri; sokakta kısa konuşmalar |
| `src/desk.rs`, `src/suite.rs`, `src/frost.rs`, `src/pusula.rs` | Laptopun masaüstü, uygulamaları, temaları ve tarayıcısı |
| `src/modem.rs`, `src/programs.rs` | Modemin sayfası; programları kurma ve kaldırma |
| `src/gadgets.rs`, `src/showroom.rs` | Telefoncuyla bilgisayarcının malları ve dükkânları |
| `src/den.rs`, `src/race.rs` | Oyun odası ve bilgisayarı; içindeki yarış oyunu |
| `src/sleep.rs`, `src/tv.rs`, `src/reel.rs` | Uyku ve yorgan; akıllı televizyon ve videoları |
| `src/world.rs`, `src/sites.rs` | Harita, yollar ve yerleşimler; kır yerlerinin yapıları |
| `tools/bake/` | `people.bin`, `shots.bin` ve `voices.bin` dosyalarını kaynaklarından üretir |
| `tools/shell/` | Launcher, kurucu ve paketleyici |
| `examples/mods/` | Örnek görev ve örnek Zig eklentisi |

Mod yazımı: [docs/MODLAR.md](docs/MODLAR.md). Bilinen eksikler: [docs/EKSIKLER.md](docs/EKSIKLER.md). Online mod ve sonraki işler: [docs/PLAN.md](docs/PLAN.md).

## Denetim

```powershell
cargo test
```

```powershell
cargo clippy --all-targets
```

`--features probe` ile derlenen sürüm, komut dosyası okuyup ekran görüntüsü ve kare süresi alan bir deneme aracı içerir (`src/probe.rs`).

## Kaynaklar

- İnsan modelleri: [MakeHuman](https://github.com/makehumancommunity/makehuman) temel ağı ve hedefleri, CC0. Lisans: `tools/bake/source/LICENSE.ASSETS.md`.
- Silah sesleri: [The Free Firearm Sound Library](https://opengameart.org/content/the-free-firearm-sound-library), CC0.
- Konuşmalar: [Chatterbox](https://github.com/resemble-ai/chatterbox) ses modeliyle üretildi, MIT.
- Arabalar, binalar, eşyalar, dokular, müzik ve diğer sesler kodla üretilir. Oyun müziği `src/music.rs`, dört radyo istasyonu ve on altı şarkısı `src/radio.rs` içindedir. İstasyonlar dinlenmese de yayına devam eder.
