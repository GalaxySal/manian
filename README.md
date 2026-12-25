# Manian

Rust ve Zig ile sıfırdan yazılmış, açık dünya aksiyon oyunu. Selim Karaca altı yıl sonra liman kenti Kordelya'ya döner ve kayıp kardeşini arar.

Manian bağımsız ve özgün bir oyundur. Rockstar Games, Take-Two Interactive veya başka bir şirketle bağlantısı yoktur; hiçbirince onaylanmamış ya da desteklenmemiştir. Oyundaki kişiler, markalar ve kurumlar kurgudur.

Manian is an independent, original game. It is not affiliated with, endorsed or sponsored by Rockstar Games, Take-Two Interactive or any other company. Its people, brands and institutions are fictional.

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
| Sol / sağ fare | Ateş / nişan | R, Q | Şarjör (kamyonette: kasayı aç, damperi kaldır), silah değiştir (basılı tut: silah çarkı) |
| V | Birinci / üçüncü şahıs | M | Harita |
| C | Radyo (basılı tut: radyo çarkı) | J | Taksi işi veya kargo vardiyası |
| H, L | Korna / siren, far | T | Telefon |
| | | Esc | Duraklat |

Suda WASD yüzer, Shift hızlandırır, Ctrl daldırır, Space yükseltir. Dalınca harita altındaki mavi çubuk kalan havayı gösterir.

Telefonda fare imleci gezdirir, sol tık dokunur, sağ tık geri gider, tekerlek kaydırır; ok tuşları ve Enter da çalışır. Telefon açıkken yürünebilir. Çekilen fotoğraflar `save/photos/` içine PNG olarak kaydedilir.

Kargo işi telefondan ya da kamyonet, van veya kamyonda J ile alınır. Firma depodan araç verir; paket kapıya elden taşınır. Hasar ödemeyi ve puanı düşürür; gecikmenin cezası yoktur, çabuk teslimat bahşiş getirir.

Evdeki laptopta E ile Lodos masaüstü açılır: dosyalar, tarayıcı, posta, notlar, radyo, harita, ışık stüdyosu, ayarlar ve oyunlar. Klavye, fare, mousepad, kulaklık gibi ışıklı donanım mağaza sitesinden alınır, renkleri Işık Stüdyosu'ndan ayarlanır.

Masaüstünün açık, koyu ve güneşe göre değişen teması ile saydam camı Ayarlar penceresindedir. Tarayıcı Pusula dikey sekmeli bir kenar çubuğu kullanır: Ctrl+T yeni sekme, Ctrl+W kapat, Ctrl+L adres, Ctrl+S kenar çubuğunu gizle, Ctrl+1-3 alan değiştir, bağlantıya sağ tık göz at.

Aile evindeki oyun odasında ayrı bir oyuncu bilgisayarı vardır. Laptopla aynı masaüstünü açar; Kıyı Ligi adlı üç boyutlu yarış oyunu yalnızca onda çalışır ve Tepe ile Liman olmak üzere iki pisti vardır. WASD ya da ok tuşları sürer, C kamerayı değiştirir, R yarışı baştan başlatır. En iyi tur kayda yazılır.

Yeni oyun prologla başlar; Enter veya Space sahneyi geçer.

Selim yaptığı işte ustalaşır: koşmak, yük taşımak, temiz araç kullanmak, atış yapmak ve kendi aracını onarmak becerilerini geliştirir. Kademeler telefondaki Beceriler sayfasındadır ve hiç gerilemez. Parklardaki demirde E ile asılıp Space ile barfiks çekilir. Av bayiindeki atış hattında on mermilik deneme yapılır. Hasarlı aracın önünde E motoru onarır; gerisini tamirci yapar.

Her şehirde bir spor kulübü vardır; ilk ders ücretsiz, üyelik aylıktır. Antrenör boks, güreş, judo ve tekvandodan birer teknik gösterir, Selim üç kez tekrar eder. Sınav ve dostça müsabaka da oradadır. Eli boşken sol tık vurur (basılı tut: sert vuruş), sağ tık savunur, savunurken Space yana kaçar. Öğrendikten sonra Space tekme atar, R tutup yere indirir; yön tuşu tekniği seçer. Çıplak elle kimse ölmez. Kavgayı Selim başlatırsa polis arar, kendini savunması suç sayılmaz, pes edene vurmak suçtur.

Pencerede E perdeyi sonuna kadar açar ya da kapatır; basılı tutulursa bırakıldığı yerde durur. Pencerenin ortasına bakınca tül, kenarına bakınca fon perde çekilir. Güneş açık pencereden yere düşer, tülde yumuşar; karartma perdesi kapalıyken uyku daha çok dinlendirir. Yeni takımlar Kervansepet'in Ev reyonundan alınır, pencerede R ile değiştirilir. Defne sabah açar, akşam kapatır, Selim'in yeni yaptığını bozmaz.

Laptopun ve telefonun interneti evdeki modemden gelir. Modem E ile açılıp kapanır, abonelik ve hız testi tarayıcıdaki Kıyı Fiber sayfasındadır.

Modemin kendi sayfası tarayıcıda `modem.kiyi` adresindedir ve abonelik bitse de açılır. Ağın durumunu düz cümlelerle söyler; ağ adı ve şifresi, bağlı cihazlar, gece kapatma, ışıklar ve yeniden başlatma oradadır. Fabrika şifresi kolay tahmin edilir: değiştirilmezse komşunun telefonu hattın bir kısmını kullanır.

Oyuncu bilgisayarı kapalıyken masaya oturunca açılır: monitörün markası, anakart ekranı, sistem ve kilit ekranı sırayla gelir. `Del` anakart ayarlarını açar, başka bir tuş açılışı hızlandırır. Monitörün arkasındaki ışık halkası Işık Stüdyosu'ndan masayla eşlenir, ekranı izler ya da kapanır. Büyük masanın yanında `C` oda müziğini açar, bir daha basınca sıradaki parçaya geçer, basılı tutunca kapatır.

Masaüstündeki Programlar penceresi programları açar, kapatır, kaldırır, internetten geri kurar ve açılışta başlatır.

Yatakta E ile yatılır: A/D uyku pozisyonunu (yan, sırtüstü, yüzüstü; Defne de aynısına döner), W/S süreyi seçer, R yorganı açar ya da örter (hazirandan eylüle ve sıcak odada kendiliğinden açıktır), E uyutur, Esc kaldırır. Uyuyunca oyun kaydedilir. Uzun süre uyumayan Selim daha çabuk nefessiz kalır.

Telefon prizde, arabada ya da taşınabilir pille şarj olur. Şarj aleti komodinin üstünde ve çalışma masasındadır; E takar, yine E geri alır. Takılıyken telefon kullanılabilir, kablonun boyunu aşınca kablo çıkar. Laptobun kendi pili ve adaptörü vardır; yanındayken C adaptörü takıp çıkarır. Kalan süre saat olarak telefonda Ayarlar > Pil sayfasında, laptopta görev çubuğunda ve Ayarlar'da yazar. Hızlı şarj aleti Lodos 9, 9 Uzun, 10 Zirve ve laptopta işe yarar; Lodos 10 Zirve mıknatıslı diske de konur (C). Sigorta kapalıyken prizler çalışmaz. R şarj aletini yanına alır; kafe masalarında ve bürolarda da priz vardır. Zirve için mıknatıslı masa standı, araç tutacağı ve kart cüzdanı satılır: standda saat, araçta sıradaki dönüş görünür, cüzdan otobüs biletini ucuzlatır, taşınabilir pil telefonun arkasına yapışır.

Televizyonda E, Yelken TV'yi açar: canlı kanallar, Vizör videoları, radyolar, hava, telefondaki fotoğraflar ve ayarlar. Yön tuşları gezdirir, E seçer, Esc geri gider, + ve - sesi değiştirir, Q kapatır. Videoda sol/sağ on saniye atlatır, yukarı/aşağı video değiştirir. Vizör'deki filmler oyun motoruyla izlenirken çekilir. Altıncı kanal Körfez Spor, oynanan maçı canlı verir: spiker Vedat Akarsel maç öncesinde, devre arasında ve maç sonunda saha kenarından konuşur, oyunu altyazıyla anlatır. E aynı saatteki diğer maça geçer; maç yokken fikstür, sonuçlar ve puan durumu görünür.

Yayalara, duraktaki yolculara ve dükkân sahiplerine E ile seslenilir. Yukarı/aşağı ne söyleneceğini, sol/sağ tavrı (sıcak, resmî, kısa) seçer; E söyler, F ayrılır. Yol sorulunca kişi eliyle gösterir ve yer haritaya işaretlenir. Aynı mahallede aynı insanlar yaşar: adını öğrendiklerin seni hatırlar, kaba davrandıkların soğur ve özür dilenince ya da zamanla yumuşar.

Bütün motorlu araçların plakası vardır (`KD 214 ALV`): harfler bölgeyi gösterir, taksi, resmî araç, jandarma ve traktörün rengi ayrıdır. Aynı araç hep aynı plakayı taşır. Oto Sanayi'de araba yıkatılır ve özel plaka seçilir: rakam ve harfler yazılır, Enter takar. Aranırken polis telsizi bindiğin aracın rengini ve plakasını okur.

Harita 60 × 60 km'dir: yedi şehir, 40 kasaba ve 75 köy vardır. Ortadaki ülkenin doğusunda buğday ovası ve Harmankent, kuzeyinde karlı dağlar ve Çamdoruk, güneyinde koylar ve Mirasol, batısında bağlar ve Valdara bulunur; otoyol, köprü ve tünellerle bağlanırlar. Aralarında kaleler, antik tiyatrolar, rüzgâr santralleri, vericiler, kamplar, seralar ve mola tesisleri bulunur; hepsinin yolu vardır ve listesi tarayıcıdaki Körfez Rehberi'ndedir.

Nermin anahtarı verince oyun seni eve götürür: kapı ekranda, küçük haritada ve atlasta ev simgesiyle durur. Defne ilk gelişinde kapıda karşılar. Selim'in eşi Defne evde kendi gününü yaşar. E ile konuşulur, sarılınır, birlikte dışarı çıkılır; yanında yürür, arabada yan koltuğa oturur. Telefondan da aranır.

Katlar arasında merdivenden yürüyerek çıkılır; dört ve daha çok katlı binalarda asansör de vardır. Kapısının yanındaki düğmeyle çağrılır, kabine binip E ile kat seçilir; gösterge geçtiği katı yazar.

Evde klima, vantilatör, kombi, çamaşır ve kurutma makinesi, sigorta kutusu ve sayaçlar E ile kullanılır. Harcanan elektrik, gaz ve su faturaya yazılır; borç çok büyürse gaz sayacı mühürlenir. Fatura sayaçtan ya da telefondaki Banka uygulamasından ödenir.

Her kasaba ve köyde bir muhtarlık vardır. Muhtar günde bir iş verir ve satılık ev gösterir. Yemek için kafe ve marketin yanında köfteci ve tatlıcı da vardır.

Her yerleşimde bir Kırlangıç Posta şubesi vardır. Burada iş verilmez; şube Selim'in yükünü alır. Ev faturaları gişede ödenir ya da ödeme talimatı verilir: talimat varken faturalar her pazartesi kendiliğinden ödenir (telefondaki Körfez Bank'tan da açılıp kapanır). Defne'ye kart, Safiye Teyze'ye erzak kolisi gönderilebilir; götürmek gerekmez. Gelen mektuplar aile evinin kapısının içine bırakılır, istediğin zaman okunur. Hiçbirinde süre yoktur.

Telefonda ve laptopta üç alışveriş yeri vardır. **Kervansepet** telefon, aksesuar, bilgisayar parçası, oyuncu donanımı ve perde, **Mandallı** kıyafet satar; kıyafet fotoğrafları Selim'in kendi üzerinde çekilir. Her gün başka ürünler indirime girer, kalple işaretlenen ürün indirime girince mesaj gelir. Sipariş hazırlanır, bir kargo firmasıyla yola çıkar ve ertesi sabah (hızlı gönderimde üç saat içinde) aile evinin kapısının içine ya da seçilirse şubeye bırakılır; paket E ile açılır. Hazırlanan sipariş iptal edilir, açılmamış paket ve giyilmemiş kıyafet geri verilir. Kurye firmasının aracıyla gelir: Selim evdeyse kapıyı çalar, dışarıdaysa paket elden alınabilir, ilgilenilmezse paket kapının içine kalır. Ürünlerin yıldızları ve yorumları oyun günleri geçtikçe çoğalır, Selim de açtığı ürünlere puan verir. **Rıhtım İlan**'da araç ve ikinci el eşya alınır, bir kez pazarlık edilir; Selim de kıyafetlerini ve oradan aldığı araçları satışa koyup gelen tekliflerden birini kabul eder ya da karşı teklif verir. Satıcıların da Selim'in de puanı vardır; iyi puanlı satıcı aynı gün gönderir, Selim'in puanı yükseldikçe teklifler çabuklaşır. Üçünün de her şehirde birer yeri vardır; Rıhtım İlan'ın görevlisi günün araçlarını sayar ve ücret karşılığı ilanları öne çıkarır. Satın alınan araçlar bırakıldıkları yerde kalır. Hiçbir paketin ya da teklifin peşinden koşmak gerekmez.

Tiyatro basamaklarına ve kale surlarına çıkılabilir. Ormanlık yerlerde geyik, geceleri tilki görülür; çömelerek yaklaşan onları daha geç ürkütür.

Okullar hafta içi açıktır: çocuklar sabah yürüyerek gelir, teneffüste bahçeye çıkar, öğleden sonra evlerine döner. Okula silahla girilmez; ders saatleri dışında ve polis ararken kapı kapalıdır. Danışmadan iş alınır, kütüphaneye kitap bağışlanır.

Üç şehrin her birinin dışında bir stadyum vardır; Körfez Ligi'nin altı takımı bu üç sahayı paylaşır. Maçlar çarşamba 20.00'de ve cumartesi 17.00'de oynanır: gişeden bilet alınır, tribünden canlı izlenir, atılan goller skor tabelasında, gazetede ve telefonda aynıdır. Maçta faul, sarı ve kırmızı kart, ofsayt ve oyuncu değişikliği vardır. Her takımın kendi oyunu vardır: kısa pas, kanattan orta, kontra atak, uzun top, önde baskı, çalım ve uzaktan şut. Devre arasında, ikinci yarının içinde ve maç sonunda ortalar dahil on dört satırlık istatistik çıkar. Anlatım tribünde yoktur, yalnızca televizyondadır. Fikstür ve puan durumu laptopta `korfezligi.kiyi` adresindedir; oradan bir takım tutulursa maç günleri haber gelir. Maç olmayan günlerde stadyum açıktır ve ortadaki topla şut çekilir. Gişedeki biletçi 09.00-19.00 arasında ve maç boyunca yerindedir, takım formalarını da satar.

Otobüsler semtler ve stadyumlar arasında numaralı hatlarda çalışır. Duraklar küçük haritada, atlasta ve telefon ile laptop haritasında otobüs simgesiyle durur. Durakta beklenince gelen hat ve süresi üstte yazar. Otobüs ön kapısını durağın önüne getirir, önce inenler iner; durağın içindeyken E ile binilir (kişi başı ₺15), yanından binilmez. Bekleyen başka yolcular da biner. İçeride E sonraki durakta indirir, Boşluk son durağa kadar uyuklatır. 01.00-05.30 arasında sefer yoktur; polis ararken şoför kapıyı açmaz.

Lodos Yazılım'ın ofislerinde geliştiriciler hafta içi çalışır. Laptop, modem, telefon ve televizyon için çıkardıkları sürümler laptopta Ayarlar > Güncellemeler'den yüklenir ve cihazı gerçekten iyileştirir. Turuncu yelekli saha ekipleri sokaktaki dolapları günceller; aynı iş ofisten alınabilir, dolabın başında E basılı tutulur. Geliştiriciler F klavyede on parmak yazar; bastıkları harf o anda ekranlarında çıkar. Kimi kodunu elle yazar, kimi kurgusal yardımcı Yakamoz'un önerilerini okur, kimi ona görev verip gelen satırları inceler. Yanlarına gidince ekranları okunur, E ile ne yaptıkları sorulur. Arada tahta başına, kahveye ya da bir arkadaşının ekranına giderler.

Şehirler arasında hızlı gitmek için merkezdeki durağın yanında sarı **OTOGAR** levhalı otomattan otobüs bileti, iskelelerde feribot bileti alınır; ikisi de E ile açılır. Feribota arabayla da binilir (tır ve dorse sığmaz). Yol saat olarak geçer. İş, görev ya da polis varken kalkmazlar. Her yeni bölgenin kendi yükü ve firması vardır: doğuda dökme buğday, kuzeyde tomruk, güneyde soğuk kasada balık, batıda üzüm. Bölge firması yalnızca kendi bölgesinde iş verir.

Tır kullanmak için telefondan Kılavuz Sürüş Kursu'na yazılınır (₺1500); belgeyi alan Uzunyol Lojistik'in dorse işlerine çıkar. Çekiciyle dorsenin altına geri girilince bağlanır; inip mafsalın yanında E sıradaki işi yapar (hava hortumu, ayaklar, pim), R takmayla ayırma arasında geçer. Geri manevrada kılavuz çizgileri görünür, ayarlardan kapatılır. Dinlenme tesislerinin yedisinde tır parkı vardır; park hâlinde kabinde E ile uyunur.

Çay köşesinde E ile çay veya kahve pişirilir, hazır olunca yine E ile doldurulur. Ayakta sol tık, otururken E veya sol tık bir yudum aldırır; koltuktan F ile kalkılır.

Apartmanlarda her daireye zil çalınır. Evde biri varsa kapıyı açar; çaya girilebilir, yardım teklif edilebilir. Girişteki panel kimin nerede oturduğunu gösterir. Boş dairenin kapısındaki ilandan ev haftalık kiralanır ya da satın alınır. Kira ödenemezse daire bırakılır, başka ceza yoktur. Ricaların süresi yoktur.

Çiftliklerin yerini tarayıcıdaki Toprak Birliği sayfası gösterir. Kâhyayla konuşup hasatta çalışılır: ekin orakla ya da ambarın önündeki traktörle biçilir, ücret biçilen sıraya göre ödenir.

Çiftlik ağılında inekler sağılır, kümesten yumurta toplanır (ikisi de günde bir kez), koyun, buzağı ve köpek sevilir. Sevilen köpek bir süre peşinden gelir.

Bisiklet ve motosiklette W hızlandırır, Shift bisiklette daha sert pedal çevirir. Sert çarpma sürücüyü düşürür.

Berberde on saç kesimi, sekiz sakal biçimi ve dokuz boya vardır. Saç ve sakal oyun günleriyle uzar; kısa saça uzun model ancak ek ücretle yapılır. Kıyafet terzide alınır, evdeki gardıropta değiştirilir. Kimse görmezken görünüş değiştirmek üç yıldıza kadar aranmayı siler.

Telefoncuda yeni telefon, kılıf, hızlı şarj aleti, mıknatıslı disk ve taşınabilir şarj; yıpranan pil de yenilenir; bilgisayarcıda hızlı disk, ağ kartı, ağ güçlendirici ve ışıklı donanım satılır. Hepsinin etkisi vardır; ikisi de telefondaki haritada listelidir.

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
| `src/spouse.rs`, `assets/defne.mn`, `assets/neighbours.mn` | Defne'nin günü ve konuşmaları |
| `src/interior.rs`, `src/stairs.rs` | Odalar ve eşyaları; merdivenler ve asansörler |
| `src/utility.rs` | Evin ısınması, elektriği, gazı, suyu, faturası ve çamaşırı |
| `src/town.rs`, `src/shore.rs`, `src/flag.rs` | Muhtarlıklar ve işleri; plajdakiler; bayraklar |
| `src/mail.rs` | Posta şubeleri, ödeme talimatı, kart, koli ve mektuplar |
| `src/league.rs`, `src/arena.rs`, `src/derby.rs` | Lig, fikstür, kadrolar ve oyun tarzları; stadyumlar ve seyirciler; canlı maç, gişe ve skor |
| `src/boot.rs`, `src/halo.rs`, `src/lofi.rs` | Bilgisayarların açılışı ve kapanışı; ekranı izleyen ışık; oda müziği |
| `src/vitals.rs`, `src/manager.rs` | Bilgisayarların donanımı ve yükü; Görev Yöneticisi |
| `src/tally.rs`, `src/mike.rs`, `src/onair.rs` | Maç istatistikleri; anlatım metinleri; canlı yayın ve spiker |
| `src/bus.rs` | Otobüs hatları, duraklar ve yolculuk |
| `src/school.rs`, `src/rollout.rs`, `src/chat.rs` | Okullar; yazılım sürümleri, ofisler ve saha ekipleri; sokakta kısa konuşmalar |
| `src/desk.rs`, `src/suite.rs`, `src/frost.rs`, `src/pusula.rs` | Laptopun masaüstü, uygulamaları, temaları ve tarayıcısı |
| `src/modem.rs`, `src/programs.rs` | Modemin sayfası; programları kurma ve kaldırma |
| `src/power.rs` | Telefonun ve laptobun pili, şarj aletleri ve kabloları |
| `src/clips.rs` | Mıknatıslı stand, araç tutacağı, cüzdan ve şarj aletini taşıma |
| `src/skill.rs` | Beceriler, parktaki barfiks demiri, atış hattı, yolda onarım |
| `src/typist.rs`, `src/coders.rs` | Bürolarda on parmak yazanlar, molaları ve ekranları; ekran metinleri `assets/coders.mn` içinde |
| `src/semi.rs`, `src/longhaul.rs` | Çekici, dorseler ve mafsal; takma ve ayırma, kurs, dorse işleri, tır parkları, kabinde uyku |
| `src/lorry.rs`, `src/haul.rs` | Kamyonet kasaları, görünen ve kayan yük, damper; yükçülerle yürüyen taşıma işleri |
| `src/patrol.rs` | Trafik polisi ve trafik jandarması: uygulama noktası, durdurma, kavşak, maç günü, kaza ve yol yardımı |
| `src/fight.rs`, `src/club.rs` | Silahsız dövüş, teknikler ve denge; spor kulübü, dersler, sınav ve müsabaka |
| `src/flats.rs`, `src/neighbours.rs` | Apartman daireleri; komşular, günlük düzenleri, ricalar ve kira |
| `src/folk.rs`, `assets/chat.mn` | Sokaktaki insanlarla konuşma, tanışıklık ve cümleler |
| `src/plates.rs` | Plakalar: üretim, çizim, özel plaka ve araç kiri |
| `src/gadgets.rs`, `src/showroom.rs` | Telefoncuyla bilgisayarcının malları ve dükkânları |
| `src/den.rs`, `src/race.rs` | Oyun odası ve bilgisayarı; içindeki yarış oyunu |
| `src/sleep.rs`, `src/tv.rs`, `src/reel.rs` | Uyku ve yorgan; akıllı televizyon ve videoları |
| `src/world.rs`, `src/sites.rs` | Harita, yollar ve yerleşimler; kır yerlerinin yapıları |
| `src/lands.rs`, `src/bridge.rs` | Dört yeni bölge, iklimleri ve otoyolları; köprüler ve tüneller |
| `src/ferry.rs` | Şehirlerarası otobüs, feribot ve iskeleler |
| `src/roadbook.rs` | Bulunan yolların diskte saklanması |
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
