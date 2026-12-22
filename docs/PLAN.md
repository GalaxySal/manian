# Yol planı

Bu belge ileride yapılacak büyük işleri anlatır. Bilinen küçük eksikler [EKSIKLER.md](EKSIKLER.md) içindedir.

## Sıra

Aşağıdakilerin hiçbirinin kodu henüz yazılmadı. Sıra, her adım bir öncekinin üstüne kurulsun diye böyle seçildi.

| # | İş | Neden bu sırada |
|---|---|---|
| 0 | Yarım kalanlar: spikerin gol bağırışı, biletçinin kayıtları, bağımsızlık yazısı | Küçük işler; ses testi biletçi bitmeden geçmiyor |
| 1 | [Perdeler](#perdeler) | Öncelikli eksik; daireler ve oyuncu odası da bunu kullanır |
| 2 | [Kurucu ve launcher görünümü](#kurucu-ve-launcher-görünümü) | Oyundan bağımsız; bağımsızlık yazısı da buraya konacak |
| 3 | [Oyuncu odası](#oyuncu-odası): monitör ve lofi müzik | Küçük ve bağımsız; ses işleriyle birlikte yapılır |
| 4 | [Şarj aletleri ve pil ömrü](#şarj-aletleri-ve-pil-ömrü) | Oyuncu odası ve laptopla aynı yerlere dokunur |
| 5 | [Plakalar](#plakalar) | Yeni araçlardan ve trafik ekiplerinden önce hazır olmalı |
| 6 | [İnsanlarla konuşma](#insanlarla-konuşma) | Komşular ve kulüpteki antrenör bunu kullanır |
| 7 | [Daireler ve komşular](#daireler-ve-komşular) | Büyük haritadaki yeni binalar da baştan daireli kurulur |
| 8 | [Beceriler](#beceriler) | Dövüş ve kamyon sürüşü buna bağlanacak |
| 9 | [Yakın dövüş sanatları](#yakın-dövüş-sanatları) | Beceri kaydını kullanır |
| 10 | [Trafik polisi ve trafik jandarması](#trafik-polisi-ve-trafik-jandarması) | Konuşma sistemini kullanır; kamyon ve tırlar gelince denetimleri buna eklenir |
| 11 | [Kamyonetler](#kamyonetler) | Tek parça araç; mevcut fizik yeter |
| 12 | [Tırlar](#tırlar) | Yeni fizik ister: çekici ve dorse |
| 13 | [Büyük harita](#büyük-harita) | Yolları tırın dönüşüne göre kurulur; en riskli iş |
| 14 | [Bürolarda F klavye](#bürolarda-f-klavye) | Bağımsız ve küçük; istenirse öne alınır |
| 15 | [Yazılımcılar kod yazıyor](#yazılımcılar-kod-yazıyor) | F klavyedeki parmak hareketini kullanır, onunla birlikte yapılır |
| 16 | [Online mod](#online-mod) | Diğerleri oturduktan sonra |

Her adım tek başına oynanabilir biter: kayıtlar açılır, testler geçer, kare hızı ölçülür, sonra sıradakine geçilir.

## Beceriler

Selim yaptığı işte zamanla ustalaşır. Puan dağıtma ekranı yoktur; beceri kullanarak ya da ders alarak gelişir.

| Beceri | Nasıl gelişir | Ne kazandırır |
|---|---|---|
| Kondisyon | Koşmak, yüzmek, bisiklet | Nefes daha uzun yeter |
| Güç | Spor salonu, koli taşımak | Yumruk etkisi artar, yükle yürüyüş hızlanır |
| Sürüş | Temiz kullanılan kilometre | Kaymada toparlamak kolaylaşır |
| Ağır vasıta | Sürüş kursu, kamyonet ve tır işleri | Tır ehliyeti, geri manevrada yardım çizgileri |
| Atıcılık | Poligon | Nişan daha az sallanır |
| Tamircilik | Kendi aracını onarmak | Onarım ucuzlar, yolda küçük tamir yapılır |
| Yakın dövüş | Kulüp dersleri | Yeni teknikler (aşağıda) |

Kurallar:

- Her becerinin beş kademesi vardır: Acemi, Alışkın, İyi, Usta, Uzman.
- **Beceri körelmez, günlük görev yoktur.** Selim her yere yetişmek zorunda kalmaz.
- Hikâye hiçbir beceriyi şart koşmaz.
- Etki küçük ve hissedilir olur: en üst kademede yaklaşık %25. Acemi Selim de oyunu bitirebilir.
- Kademeler telefondaki yeni **Beceriler** uygulamasında görünür. Kademe atlayınca kısa bir bildirim çıkar.

Teknik: yeni `src/skill.rs`; kademeler kayda eklenir, eski kayıtlarda sıfırdan başlar. Bugünkü `breath`, `punch` ve yol tutuş değerleri bu dosyadan çarpan alır.

## Yakın dövüş sanatları

Bugün tek bir yumruk vardır ve her isabet aynı hasarı verir. Bunun yerine kulüplerde öğrenilen gerçek bir sistem gelir.

### Branşlar

| Branş | Karakteri | Örnek teknikler |
|---|---|---|
| Boks | Hızlı el, iyi savunma | Direkt, kroşe, aparkat, eskiv |
| Güreş | Yakın mesafe | Dalış, kapma, yere indirme |
| Judo | Rakibin hızını kullanır | Kalça atışı, süpürme, tutuş |
| Tekvando | Uzun mesafe | Ön tekme, yan tekme, dönerek tekme |

### Öğrenme

- Şehirlere spor kulübü binaları gelir: minder, ring, kum torbası, soyunma odası, resepsiyon.
- Üyelikle ders alınır. Ders kısa ve oynanarak öğretilir: antrenör gösterir, Selim tekrarlar.
- Kum torbası ve gölge çalışması tek başına da yapılır.
- Kademe sınavı ve dostça müsabaka vardır. Müsabakada hakem, eldiven ve kask bulunur; pes etmek her an mümkündür.
- Dersin saati Selim'e göre ayarlanır; kaçırılan ders ceza getirmez.

### Dövüş

- Hafif vuruş, ağır vuruş, blok, kaçınma, tutuş. Klavye ve gamepad için ayrı düzen; tuşlar değiştirilebilir.
- Denge çubuğu: dengesi biten rakip sendeler, yere düşer ya da pes eder. **Silahsız dövüş öldürmez**, rakip bayılır veya teslim olur.
- Vuruş, savurma ve düşme animasyonları iki kişiyi birlikte hareket ettirir; el ve ayak rakibe gerçekten değer.

### Yasal ve düzgün kalması için

- Eğitim yalnızca ruhsatlı kulüplerde, antrenör ve kurallarla verilir. Antrenörler ilk derste şunu söyler: teknik sporda ve kendini savunmada kullanılır.
- Kavgayı Selim başlatırsa polis aranır; saldırıya karşılık verirse meşru müdafaa sayılır. Pes eden veya yerdeki birine vurmak her zaman suçtur.
- Çocuklara, Defne'ye ve hayvanlara zarar verilemez; bu bugünkü gibi kalır.
- Kan ve yaralanma gösterimi artmaz, sakat bırakan teknik yoktur.
- Kulüp, antrenör, turnuva ve kuşak adları kurgusaldır. Gerçek federasyon adı veya amblemi kullanılmaz, kimseye benzeyen karakter yapılmaz.

Teknik: yeni `src/fight.rs` (durumlar, teknikler, denge) ve `src/club.rs` (bina içi, ders, müsabaka); `city::Use` içine `Club`. Kulüpler mevcut binaların kullanımını değiştirir, ev ve dükkân yerleri kaymaz.

## Kamyonetler

Kısa burunlu, kabini motorun üstünde, dayanıklı iş araçları. Çizgileri ve adları bize ait olur; gerçek bir markanın adı, amblemi veya ızgarası kullanılmaz.

| Araç (geçici ad) | Boy | Kasa seçenekleri |
|---|---|---|
| Yıldız Çınar 35 | 5,9 m | Açık kasa, kapalı kasa |
| Yıldız Çınar 75 | 7,6 m | Tenteli, soğutuculu, damperli |

- Yük kasada görünür: çuval, kasa, süt güğümü, inşaat malzemesi. Bağlanmayan yük sert sürüşte kayar.
- Yük ağırlaştıkça kalkış ve fren uzar, arka makas çöker.
- Kapı, kapak, damper ve tente gerçekten açılır.
- Pazarda, sanayide, köyde ve trafikte görülür; satın alınabilir.
- Yeni işler: köyden hale sebze, sanayiye malzeme, evden eve taşıma. Mevcut kargo sistemine (`src/cargo.rs`) firma olarak eklenir.

Teknik: `src/cars.rs` bugün 15 araç tanımlar. Kabin ile kasa ayrı parça olur; böylece altı kombinasyon altı ayrı model istemez.

## Tırlar

| Parça (geçici ad) | Boy | Not |
|---|---|---|
| Yıldız Atlas 480, çekici | 6,0 m | Yataklı kabin, hava freni sesi |
| Tenteli dorse | 13,6 m | Genel yük |
| Soğutuculu dorse | 13,6 m | Gıda; soğutucu sesi |
| Tanker | 12,0 m | Süt ve su |
| Alçak dorse | 13,0 m | Traktör ve iş makinesi |

- Dorse gerçekten ayrılır ve takılır: geri yanaş, kilitle, hortumları bağla, ayakları kaldır.
- Virajda dorse içeriden döner, geri giderken ters yöne kaçar, çok keskin açıda kabine dayanır.
- İlk iki kademede yardımlar açıktır: geri çizgileri ve yavaşlatılmış direksiyon. Ayarlardan kapatılabilir.
- Ağır vasıta kursu bitmeden tır işi verilmez.
- Mola yerlerine tır parkı gelir. Uzun yolda kabinde uyunur, mevcut uyku sistemi kullanılır. Teslim süreleri geniş tutulur.
- Trafikte de tır görülür. Yapay sürücüler dar sokaklara girmez, dönüşte geniş açar.

Teknik: bugün römork desteği yok. `src/phys.rs` içine iki gövdeyi bağlayan bir mafsal gelir ve ilk iş olarak tek başına denenir. Trafikteki dorse çekicinin izini hesapla takip eder, tam fizik çalıştırmaz. Trafikte aynı anda en çok dört tır bulunur.

## Trafik polisi ve trafik jandarması

Bugün polis şehirde, jandarma kırda devriye gezer ve suç işlenince peşe düşer; trafik kurallarını denetleyen birim yoktur.

| | Trafik polisi | Trafik jandarması |
|---|---|---|
| Bölge | Şehir içi | Kasaba, köy ve kır yolları |
| Kıyafet | Lacivert üniforma, beyaz şapka, reflektörlü yelek | Haki üniforma, reflektörlü yelek |
| Araç | Doruk Ege trafik aracı, motosiklet | Alazan Yayla trafik aracı, motosiklet |
| Görevi | Kavşak yönetimi, park ve ışık denetimi, maç günü yönlendirme | Hız kontrolü, yol kontrol noktası, tır ve traktör denetimi |

### Nasıl çalışır

Karar (23 Aralık 2026): **trafik kuralları Selim'i bağlamaz.** Hız, kırmızı ışık, ters yön, park veya kask yüzünden durdurulmaz, ceza almaz, aranmaz. Trafik ekipleri dünyayı canlı gösterir.

- **Denetim yapay sürücüleredir:** hız yapan ya da kırmızıda geçen araç kenara çekilir, memur cama gider, ceza yazar ve araç yoluna devam eder.
- **Uygulama noktası:** dubalar, uyarı levhası ve tepe lambası vardır. Memur Selim'e geç işareti yapar.
- **Kavşak ve maç günü:** trafik polisi düdük ve el işaretiyle akışı yönetir, stadyum çevresini düzenler.
- **Kaza:** çevreyi dubalarla kapatır, trafiği yönlendirir, ambulans ve çekici çağırır. Yolda kalana yardım eder; Selim'e de.
- **Konuşma:** Selim yanlarına gidip yol durumunu sorabilir.
- **Suç başka:** birine çarpmak, araç çalmak veya silah kullanmak bugünkü aranma sistemini başlatmaya devam eder. Yakındaki trafik ekibi de buna katılır.
- Üniforma, arma ve araç giydirmesi kurgusaldır; gerçek kurum amblemi kullanılmaz.

Teknik: yeni `src/patrol.rs`. Araçlar mevcut modellerin giydirmesidir. Oyuncunun çevresinde aynı anda en çok bir uygulama noktası ve iki trafik ekibi bulunur; kare hızı buna göre ölçülür.

## Büyük harita

### Hedef

| | Bugün | Hedef |
|---|---|---|
| Hücre | 512 × 512 | 1024 × 1024 |
| Boyut | 30 × 30 km | 60 × 60 km |
| Alan | 900 km² | 3.600 km² (4 kat) |
| Şehir | 3 | 7 |
| Kasaba | 14 | 40 |
| Köy | 26 | 75 |

Karar (23 Aralık 2026): harita dört kat büyüyecek. Yollar boş kalmasın diye yerleşim sayısı da artar ve yeni topraklar tek seferde değil, dört bölge hâlinde açılır. Alanın bir kısmı deniz ve dağ olarak kalır; yerleşimler yolların çevresinde toplanır.

### Yeni bölgeler

Bugünkü ülke olduğu gibi ortada kalır. Çevresindeki deniz ve boş kıyılar yeni karalara dönüşür:

| Bölge | Arazi | Şehir | Kendine özgü işi |
|---|---|---|---|
| Doğu | Geniş ova, tahıl siloları | Lojistik ve sanayi kenti | Tır taşımacılığı |
| Kuzey | Yaylalar, virajlı geçitler, çam ormanı | Dağ kenti | Kereste, yayla ürünleri |
| Güney | Adalar, koylar | Küçük liman kenti | Balıkçılık, feribot |
| Batı | Bağlar, zeytinlikler, tarihî yerler | Eski taş kent | Bağ bozumu, turizm |

Bölgeler otoyol, uzun köprü ve tünelle bağlanır. Otoyol kavşakları tırın dönüş yarıçapına göre çizilir.

Şehirler birbirine benzemez: her birinin yapı tipi, renkleri, ağaçları, dükkân dağılımı ve iki üç kendine özgü yeri olur.

### Eski kayıtların korunması

En büyük risk budur. Binaların kimliği ve görünüşü hücre numarasından türetilir (`src/city.rs`), yani numaralar kayarsa Selim'in evi dahil her şey değişir. Bu yüzden:

1. Harita her yönde 256 hücre büyür ve bugünkü hücreler **numaralarını korur**: yeni aralık −256 ile 767 arasıdır. 256, en büyük harita parçası olan 32'nin katıdır; parçalar da yerinde kalır.
2. Eski arazi formülü eski sınırlar içinde aynen çalışır, yeni kara ondan sonra eklenir. Rastgele sayı sırası bozulmaz.
3. Yeni köy, kasaba ve şehirler listelerin sonuna eklenir ve boştaki sahip numaralarını alır.
4. İşe başlamadan bugünkü haritanın özeti çıkarılır: yükseklik, yol, bina kimlikleri. Bir test, büyümeden sonra eski bölgenin aynı kaldığını denetler. Yalnızca yeni yolların bağlandığı kıyı hücreleri istisnadır ve listelenir.

### Kare hızının korunması

Uzaktaki yerler zaten yüklenmediği için haritanın büyümesi tek başına kareyi yavaşlatmaz. Asıl risk bellek, açılış süresi ve daha yoğun şehirlerdir.

| Ölçü | Sınır |
|---|---|
| Kare hızı | Bu bilgisayarda en az 100 FPS, üç sürücüde de |
| Takılma | Yeni bölgeye girerken tek kare en çok 25 ms (bugün 25-45) |
| Harita verisi | Yaklaşık 23 MB (bugün 6 MB) |
| Açılış | Bugünkü sürenin en çok 1,5 katı; ilk açılış daha uzun olabilir |

Bunun için:

- Büyümeden **önce** altı noktada kare hızı, açılış süresi ve bellek ölçülür; her adım bununla karşılaştırılır.
- Yeni arazi çok çekirdekte üretilir. Sonuç diske yazılır ve sonraki açılışlarda okunur; sürüm değişince yeniden üretilir.
- Yol bulma bölge bölge çalışır. Bugün bütün haritayı tarar; dört kat alanda bu açılışı uzatır.
- Uzaktaki şehir tek bir basit siluet olarak çizilir.
- Trafik ve yaya sayısı harita ile büyümez; yalnızca oyuncunun çevresinde yaşar.
- Harita ekranı bölgelere bölünür, yalnızca görünen kısım çizilir.
- Bir adım 100 FPS'nin altına düşürürse, düzeltilmeden sıradakine geçilmez.

### Adımlar

1. Bugünkü haritanın özeti ve ölçümler.
2. Numaralama ve boyut değişikliği, çevre henüz yalnızca deniz. Oyun birebir aynı kalmalı.
3. Bütün yeni kara, dağ ve kıyılar; kıtanın dış çizgisi bir daha değişmez.
4. Köprü ve tünel: birer örnekle ayrı denenir, sonra otoyollar.
5. Doğu bölgesi: şehir, kasabalar, köyler, tır işleri.
6. Kuzey, güney ve batı; her biri kendi başına bitirilir ve ölçülür.
7. Harita ekranı, yol tarifi, otobüs hatları ve radyo haberlerinin yeni yerleri tanıması.
8. Hızlı ulaşım: mesafeler artacağı için şehirler arası otobüs ve feribot.

### Riskler

- **Boş görünmek.** Yeni bir bölge, kendine ait en az bir iş, bir görülecek yer ve bir yerleşim olmadan açılmaz.
- **Dört kat iş.** Bu, plandaki en büyük kalemdir. Bölge bölge ilerlendiği için arada durulursa oyun yine eksiksiz oynanır.
- **Uzak noktalarda titreme.** Merkezden 30 km ötede sayıların hassasiyeti yaklaşık 2 mm'ye iner. El ve direksiyon gibi yakın ayrıntılar orada ayrıca kontrol edilir.
- **Uzun yolculuk.** Hikâye görevleri bugünkü bölgede kalır; yeni yerler isteğe bağlıdır.
- **Köprü ve tünel.** İkisi de yenidir; bugünkü yollar hep arazinin üstünden gider. Ayrı ayrı denenecek.

## Karar bekleyenler

Yanıt gelene kadar öneriler geçerlidir.

| Soru | Öneri |
|---|---|
| Hangi dövüş branşları? | Boks, güreş, judo, tekvando |
| Araç adları? | Yıldız Çınar ve Yıldız Atlas; kullanmadan önce gerçek marka olup olmadığına bakılacak |
| Yeni dört şehrin adı? | İş başlarken birlikte seçilecek |

## İnsanlarla konuşma

Bugün öğrenci, öğretmen, yazılımcı, saha ekibi ve plajdakiler tek bir cümle söyler; sokaktaki yayalarla konuşulamaz.

- **Herkesle konuşulur:** yaya, esnaf, duraktaki yolcu, komşu. Yaklaşıp Kullan tuşuna basınca kişi durur, Selim'e döner ve bakar.
- **Karşılıklı konuşma:** iki ile dört seçenek çıkar: selam ver, hâl hatır sor, yol sor, iş sor, vedalaş. Seçenek Selim'in tavrını da belirler: sıcak, resmî, kısa.
- **Duruma uyar:** kişi mesleğine, saate, havaya, yere ve az önce olanlara göre konuşur. Yağmurda koşan biri kısa keser, maç sonrası taraftar maçı anlatır.
- **Yol sorma işe yarar:** tarif edilen yer haritaya işaretlenir.
- **Tanışıklık:** adını öğrendiğin kişi seni hatırlar. Kaba davranılan kişi soğur, sonra yeniden yumuşayabilir.
- Konuşmak istemeyen kişi nazikçe geçer. Çocuklarla yalnızca bugünkü kısa selamlaşma olur.
- Aynı cümle kısa sürede tekrar etmez. Anlamsız mırıldanma kullanılmaz: kaydı olmayan söz yalnızca altyazıyla geçer.

Teknik: `src/chat.rs` tek cümleden konuşma ağacına geçer; metinler hikâyedeki gibi ayrı bir dosyada durur. Yeni sesler önce örnek olarak dinletilir, onaydan sonra kaydedilir.

## Daireler ve komşular

Bugün apartmanlarda her katta tek bir ev vardır ve içinde komşu yaşamaz.

### Daireler

- Her katta binanın genişliğine göre iki ile dört daire olur. Kapılarda numara, zil, paspas ve ayakkabılık bulunur.
- Girişte adların yazdığı zil paneli ve posta kutuları vardır. Kapılar çalınır, dürbün ve zil çalışır.
- Planlar farklıdır: stüdyo, 1+1, 2+1, 3+1. Her dairenin eşyası içinde yaşayana göre değişir.
- Selim boş daireyi kiralayabilir ya da satın alabilir. Başkasının dairesine ancak davetle girilir.
- Pencerelerin ışığı evdekilere göre yanar.

### Komşular

- Selim'in apartmanında adı, işi, ailesi ve günlük düzeni olan **altı ile sekiz kalıcı komşu** yaşar. İşe gider, alışverişten döner, merdivende ve asansörde karşılaşılır.
- Diğer apartmanlarda da oturanlar vardır; bina numarasından türetildikleri için her gelişte aynı kişilerdir.
- Komşuluk ilişkisi: çaya davet, aşure getirme, anahtar bırakma, koli teslim alma, taşınana yardım, yönetici toplantısı.
- Gece yüksek müzik açılırsa komşu kapıyı çalar. Duvardan boğuk televizyon ve ayak sesi gelir.
- Defne de komşuları tanır ve onlardan söz eder.
- Hepsi isteğe bağlıdır: davete gitmemek ilişkiyi bozmaz, süreli görev yoktur.
- Komşulara saldırılamaz; aile evindeki çocuklar bugünkü çocuk kurallarına uyar.

### Teknik ve hız

- Kapı ve daire numarası bina kimliğine eklenir, binalar değişmez. Eski kayıtta alınmış evler Selim'in dairesi olarak kalır.
- Yalnızca Selim'in bulunduğu kat ve daire kurulur; kapalı kapıların arkası çizilmez. Aynı anda en çok altı komşu canlandırılır, diğerlerinin yeri saatten hesaplanır.
- Yeni dosyalar: `src/flats.rs` (kat planı, kapılar), `src/neighbours.rs` (kişiler, günlük düzen, ilişki).

## Kurucu ve launcher görünümü

Bugün ikisi de yerli Windows penceresidir, GDI+ ile çizilir ve animasyonsuzdur. Windows'un pencere yöneticisi (DWM) ile uyumlu, akıcı ve akrilik yüzeyli hâle gelirler.

### Görünüm

- **Akrilik yalnızca sağ paneldedir:** arkasındaki masaüstü bulanık görünür, üstünde yazının her zaman okunmasını sağlayan koyu ya da açık bir ton durur. Soldaki sokak görüntüsü net kalır.
- Köşe yuvarlaklığı, gölge ve kenarlık Windows'un kendisinden gelir; taklit çizilmez.
- **Yapay zekâ arayüzü gibi durmaz:** mor-mavi geçiş, parlayan kenar, her yerde yuvarlak kart, emoji, süslü slogan yoktur. Mevcut kimlik korunur: kiremit rengi, kâğıt tonu, Bahnschrift başlık, düz çizgiler ve oyundan gerçek görüntü.

### Animasyon

- Pencere açılma, küçülme ve kapanmada Windows'un kendi animasyonunu kullanır.
- Ayar değişince değer kısa bir kaymayla yer değiştirir; düğmeler basınca hafifçe çöker; tema geçişi yumuşaktır. Süreler 120-200 ms arasındadır.
- Kurulum çubuğu gerçek ilerlemeyi gösterir, sahte dolmaz.
- Oyna'ya basınca sokak görüntüsü hafifçe yaklaşır ve oyuna geçilir. Animasyon hiçbir tıklamayı bekletmez.
- Hareket ekranın yenileme hızına uyar. Hiçbir şey değişmiyorsa pencere yeniden çizilmez.

### Hatasız çalışması için

- Akrilik, Windows 11 22H2 ve sonrasının resmî DWM özelliğiyle yapılır. Belgelenmemiş yöntem kullanılmaz.
- Eski Windows'ta, saydamlık kapalıyken, pil tasarrufunda veya yüksek karşıtlıkta düz renge döner; pencere yine eksiksiz görünür.
- Windows'ta animasyonlar kapalıysa bizimkiler de kapanır.
- Ekran kartı çizimi başlatılamazsa bugünkü GDI+ çizimi devreye girer: kurucu her bilgisayarda açılmalıdır.
- Denenecekler: %100, %125, %150 ve %200 ölçek, iki ekran arasında taşıma, açık ve karanlık tema, klavyeyle kullanım, açılışta beyaz parlama olmaması.

Teknik: `tools/shell/src/paint.rs` Direct2D ve DirectComposition'a geçer; ikisi de Windows ile gelir, kurucu dosyası büyümez. Çizim komutları aynı kalacağı için ekranlar yeniden yazılmaz.

## Şarj aletleri ve pil ömrü

Bugün telefonun pili ve prizde kablolu küçük bir şarj aleti vardır; telefon açıkken takılı kalamaz. Laptobun pili yoktur. Pilin ne kadar süreceği hiçbir yerde saat olarak yazmaz.

### Gerçek şarj aletleri

- **Telefon:** adaptör, USB-C kablo ve telefondaki yuva ayrı parçalardır. Kablo prizden telefona gerçekten uzanır, ucu yuvaya oturur, telefon kaldırılınca kablo da gelir.
- **Laptop:** kendi adaptörü olur: prize giren fiş, kalın kablo, güç kutusu, ince kablo ve laptobun yanındaki yuva. Takılıyken küçük bir ışık yanar: dolarken turuncu, dolunca beyaz.
- Selim takıp çıkarırken eli kabloyu tutar; takılma sesi duyulur.
- Telefon şarjdayken de kullanılabilir, kablo boyu kadar uzaklaşılabilir. Fazla uzaklaşınca kablo çıkar.
- Şarj aleti eşyadır: evde durur, çantaya alınır, kafede ve büroda prize takılır. Yanlış alet takılmaz; zayıf alet yavaş doldurur.
- Elektrik kesikse priz çalışmaz. Araçta telefon, araç şarjı ile dolar.
- Aletlerin markası kurgusaldır, üstünde gerçek marka veya onay işareti bulunmaz.

### Hızlı şarj

- Yalnızca destekleyen cihazlarda çalışır: Lodos 9, Lodos 9 Uzun, Lodos 10 Zirve ve laptop. Bugün hızlı şarj aleti bütün telefonları hızlandırır; bu değişir.
- Hem cihaz hem adaptör desteklemelidir. Biri desteklemiyorsa normal hızda dolar ve ekranda nedeni yazar.
- Gerçekteki gibi %80'e kadar hızlı, sonrasında yavaş dolar. Tablodaki süre tam dolum içindir.
- Takılınca ekranda "Hızlı şarj" ve kalan süre görünür. Mağazada desteklenen cihazlar yazar.
- Eski kayıtta hızlı şarj aleti alınmış ama telefon desteklemiyorsa aletin parası iade edilir.

### Amiral gemisi: Lodos 10 Zirve

Geçici addır; gerçek bir ürün adı olup olmadığına bakılır. Tasarımı özgündür, mevcut bir telefona benzetilmez.

- Lodos ailesinin en pahalı ve en iyi telefonu: ince çerçeve, metal gövde, en iyi kamera, gece çekimi, daha parlak ve akıcı ekran.
- **Mıknatıslı kablosuz şarj:** arkasındaki halka, şarj diskini kendine çeker ve hizalar. Disk küçük bir tık sesiyle oturur, ekranda dolum halkası açılır.
- Mıknatıslı aksesuarlar: masa standı, araç tutacağı, taşınabilir pil, cüzdan. Standda yatay durunca saat ve hava gösterir.
- Taşınabilir pil telefonun arkasına yapışır ve elde gerçekten görünür. Araç tutacağında telefon yol tarifini gösterir.
- Kılıfların mıknatıslı olanları vardır; olmayan kılıfla disk tutunmaz ve bu satın almadan önce yazar.
- Kablosuz şarj kablodan yavaştır. Telefon ısınınca hız düşer ve ekranda yazar.
- Bu teknolojinin adı ve simgesi bize aittir; başka bir şirketin adı veya işareti kullanılmaz.

### Net pil süreleri

Süreler oyun saatidir (bir oyun saati iki dakika sürer). Tablo hedeftir, oynanarak ayarlanır.

| Cihaz | Kullanırken | Beklemede | Dolum | Hızlı dolum |
|---|---|---|---|---|
| Başlangıç telefonu | 10 saat | 2 gün | 2 saat | Desteklemez |
| Lodos 8 Mini | 15 saat | 3 gün | 2 saat | Desteklemez |
| Lodos 9 | 20 saat | 4 gün | 1 saat 20 dk | 40 dk |
| Lodos 9 Uzun | 30 saat | 6 gün | 1 saat | 30 dk |
| **Lodos 10 Zirve** (amiral gemisi) | 26 saat | 5 gün | 1 saat | 25 dk; mıknatıslı 45 dk |
| Laptop | 8 saat | 5 gün | 2 saat | 1 saat |

- Ekranda yüzde ile birlikte kalan süre yazar: "%64, yaklaşık 6 saat 20 dk". Şarjda "50 dk sonra dolu" yazar.
- Süre gerçek tüketimden hesaplanır. Parlaklık, müzik, oyun, harita ve ışıklı donanım süreyi kısaltır; ayarlarda hangisinin ne kadar harcadığı görünür.
- %20'de ve %5'te uyarı gelir. Pil bitince cihaz kapanır, laptoptaki notlar ve açık pencereler kaybolmaz.
- Pil tasarrufu modu vardır; açılınca kazandırdığı süre yazar.
- **Pil sağlığı:** ayarlarda yüzde olarak görünür. Çok yavaş düşer: her 100 tam dolumda yaklaşık %3, en az %80. Telefoncu ve bilgisayarcı pili yeniler. Cihaz kendiliğinden bozulmaz.
- Mağazada her cihazın süresi satın almadan önce saat olarak yazar.
- Uyurken geçen saatler de hesaba katılır: takılı cihaz sabah dolu olur.
- Pil hikâyeyi kilitlemez: görev araması telefon kapalıysa sonra yeniden gelir.

Teknik: telefon ve laptop aynı pil hesabını kullanır; yeni `src/power.rs`, bugünkü `run_battery` buraya taşınır. Eski kayıtta laptop %100 dolu ve şarj aletiyle başlar.

## Perdeler

Öncelikli eksik. Bugün evlerin penceresinde iki yanda duran ince birer perde vardır; kapanmaz, kıpırdamaz ve ışığı değiştirmez. Diğer binalarda hiç perde yoktur.

### Türler

| Tür | Nerede |
|---|---|
| Tül | Salon ve oturma odası; gündüz içeriyi gizler, ışığı yumuşatır |
| Fon perde | Salon; tülün önünde, kalın kumaş |
| Karartma perdesi | Yatak odası ve oyuncu odası |
| Stor ve zebra | Mutfak, oyuncu odası, küçük evler |
| Jaluzi | Büro, okul, karakol |
| Kepenk | Dükkânlar; kapanınca iner |

Tül ile fon perde aynı pencerede birlikte bulunur, ayrı ayrı açılır.

### Kullanım

- Pencereye yaklaşıp Kullan tuşuna basınca açılır ya da kapanır; basılı tutunca istenen yerde durur. Selim'in eli kumaşı gerçekten tutup çeker, storda zinciri kullanır.
- Kumaş kornişte halkalarla kayar, açılınca pililer toplanır, kapanınca düzleşir. Bırakınca hafifçe sallanıp durur.
- Pencere açıkken rüzgârla dalgalanır; Selim yanından geçince kıpırdar.
- Korniş, kumaş ve stor sesleri ayrıdır.
- Akıllı ev istenirse: motorlu perde bilgisayarcıdan alınır, telefondan ve saate göre açılır.

### Işık

- Oda ışığı perdeye göre değişir: açıkken güneş yere düşer, tülde yumuşar, karartmada oda gündüz bile loş olur.
- Karartma açıkken uyumak daha iyi dinlendirir; oyuncu odasında ekran ve RGB daha belirgin görünür.
- Gece içeride lamba yanıyorsa dışarıdan perdenin rengiyle ışıldar, kapalı perdede yalnızca siluet görünür.
- Dışarıdan bakınca pencere, içerideki perdenin gerçek hâlini gösterir.

### Dünya

- Defne sabah perdeleri açar, akşam kapatır; Selim'in yaptığını hemen bozmaz.
- Komşuların perdeleri günlük düzenlerine uyar: kimi geç kalkar, kimi hep tül kapalı oturur.
- Ev perdesi mağazadan seçilir: renk, desen, kumaş. Kumaş renkleri odaya uyumlu gelir.
- Her pencerenin perde durumu kayda yazılır.

### Teknik ve hız

- `src/interior.rs` içindeki sabit perde, hareketli ayrı bir parçaya dönüşür; yeni `src/drapes.rs`.
- Kumaş tam benzetimle değil, pililere uyan hafif bir dalga hesabıyla oynar ve yalnızca hareket ederken hesaplanır.
- Uzaktaki pencerelerde bugünkü gibi dokuya çizilir; perdenin açık ya da kapalı olduğu renkten anlaşılır.
- Üç sürücüde de aynı görünmesi ve 100 FPS'nin korunması ölçülür.

## Plakalar

Bugün araçların önünde ve arkasında boş, beyaz bir levha vardır.

- Bütün araçlarda okunabilen plaka olur: otomobil, motosiklet, otobüs, kamyonet, tır, dorse ve traktör.
- Düzen `KD 214 ALV` gibidir: bölgenin iki harfi, üç rakam, üç harf. Kordelya `KD`, Taşhisar `TH`, Demirkent `DK`; yeni şehirler kendi kodunu alır. Düzen ve renkler kurgusaldır, gerçek bir ülkenin plakasına benzetilmez.
- Taksi, resmî araç, jandarma ve tarım aracı plakalarının rengi ayrıdır.
- Plaka aracın kimliğinden üretilir: aynı araç her zaman aynı plakayı taşır, iki araçta aynısı olmaz. Kaba harf üçlüleri kullanılmaz.
- Selim kendi aracına garajda özel plaka seçebilir. Yazılan metin denetlenir.
- Plaka işe yarar: telefonda, ilanlarda, görevlerde ve polis telsizinde geçer.
- Gece arka plaka aydınlanır, kirli araçta plaka da kirlenir.

Teknik: harfler tek bir doku yaprağından okunur, her araca ayrı doku üretilmez. Uzaktaki araçta yazı çizilmez.

## Oyuncu odası

### Monitör

- Monitörün alt çerçevesine ve arkasına bize ait kurgusal bir marka gelir; geçici ad **Poyraz Ufuk 27**. Açılışta ekranda da marka görünür. Ad kullanılmadan önce gerçek bir marka olup olmadığına bakılır.
- Arkasında halka biçiminde RGB ışık olur ve duvarı gerçekten boyar.
- Işık Stüdyosu'ndan yönetilir: sabit, nefes, dalga, gökkuşağı, müzik. Ek olarak **ekranı izle** gelir: arkadaki ışık ekrandaki görüntünün rengini alır.
- Klavye, fare ve kasa ışığıyla eşlenebilir, kapatılabilir.

### Uygulamalar

Kural: Selim'in laptobunda ve oyuncu bilgisayarında **Electron benzeri, içinde tarayıcı çalıştıran uygulama bulunmaz**. Hepsi yerli ve ekran kartıyla hızlandırılmıştır.

- Mevcut 15 program zaten böyledir: oyunun kendi çizim koduyla ekran kartında çizilir. Eklenecek her program aynı yolu kullanır.
- Hikâyede de böyle görünür: programlar anında açılır, akıcı kayar ve az yer kaplar. Programlar sayfasında boyutu ve "Yerli, GPU hızlandırmalı" bilgisi yazar.
- Görev Yöneticisi her program için ekran kartı süresi ve bellek gösterir. Değerler gerçekten ölçülür; ölçülemeyen değer uydurulmaz, gösterilmez.
- Görüntüsü değişmeyen pencere yeniden çizilmez; oyunun kare hızı korunur.
- Kurucu ve launcher da yerli programlardır, onlarda da tarayıcı motoru kullanılmaz.

### Bilgisayarların açılışı

Bugün bilgisayar kapalıyken açılınca kısa bir açılış ekranı görünür, ardından kilit ekranı gelir. Güç düğmesi, donanım denetimi ve gerçek bir kapanış yoktur; laptop ile oyuncu bilgisayarı aynı biçimde açılır.

| | Laptop | Oyuncu bilgisayarı |
|---|---|---|
| Açma | Kapak kaldırılır, güç tuşuna basılır | Kasadaki güç düğmesine basılır |
| Donanım | Tuş ışığı yanar, fan hafifçe döner | Tek bip, fanlar hızlanıp yavaşlar, RGB sırayla yanar |
| Ekran | Marka, dolum halkası | Monitör uyanır, monitör markası, anakart ekranı: işlemci, bellek, diskler |
| Sonra | Liman yükleme ekranı, kilit ekranı, masaüstü | Aynısı; ardından başlangıç programları |
| Süre | Yaklaşık 6 saniye | Yaklaşık 9 saniye |

- Hızlı disk takılıysa açılış gerçekten kısalır. Bilgisayarcıda satılan bellek ve disk açılış ekranında doğru değerleriyle görünür.
- **Uykudan dönüş anidir:** kapağı açınca ya da fareyi oynatınca bir saniyede kilit ekranı gelir. Günlük kullanımda beklenmez.
- Açılış herhangi bir tuşla hızlandırılabilir.
- Kilit ekranında PIN girilir; Selim kendi girer, oyuncudan gerçek parola istenmez.
- Anakart ayarları ekranı açılışta `Del` ile açılır: saat, fan hızı, ışık, açılış sırası.
- Güncelleme varsa kapanışta kurulur ve ilerlemesi gerçek sürüme bağlıdır.
- Kapanırken açık programlar kapanır, kaydedilmemiş not varsa sorar. Kapağı kapatmak uyku, güç tuşunu uzun basmak zorla kapatmadır; ertesi açılışta bunu söyler.
- Laptobun pili bittiyse açılmaz, boş pil simgesi gösterir. Elektrik kesilince oyuncu bilgisayarı kapanır.
- İşletim sistemi, anakart ve logolar kurgusaldır; gerçek bir sistemin açılış ekranı ya da sesi taklit edilmez.

### Lofi müzik

- Odadaki hoparlörden sakin bir lofi müzik çalar: yumuşak elektrikli piyano, hafif davul, sıcak bas, plak çıtırtısı.
- Müzik **tamamen özgündür**, oyunun mevcut müzik koduyla üretilir; hazır parça, örnek kayıt veya bilinen bir melodi kullanılmaz.
- En az sekiz parça olur, birbirine yumuşak geçer ve hemen tekrar etmez. Gece daha yavaş, yağmurda daha loş parçalar öne çıkar.
- Ses hoparlörün yerinden gelir: odadan çıkınca kısılır, kapı kapanınca boğulur. Kulaklık takılınca net duyulur.
- Bilgisayardan veya hoparlörden açılır, kapanır, parça atlanır. Yarış oyunu veya konuşma başlayınca kendiliğinden kısılır.
- İki örnek parça önce kullanıcıya dinletilir; onaydan sonra kalanı yapılır.

Teknik: `src/den.rs`, `src/rig.rs` ve `src/music.rs`. Işık için en çok bir ek lamba kullanılır.

## Bürolarda F klavye

Bürolarda çalışanlar Türkçe F klavye kullanır ve on parmak yazar.

- Büro klavyelerinin tuşlarında F dizilimi yazar: üst sıra `F G Ğ I O D R N H P Q W`, orta sıra `U İ E A Ü T K M L Y Ş X`, alt sıra `J Ö V C Ç Z S B . ,`.
- Eller temel sırada durur: sol el `U İ E A`, sağ el `K M L Y`, başparmaklar boşlukta.
- Her harfe doğru parmak basar; basılan tuş iner, parmak sonra temel sıraya döner. Yazan kişi klavyeye değil ekrana bakar.
- Yazma hızı ve duraklamalar kişiden kişiye değişir. Tuş sesi parmak hareketiyle aynı anda gelir.
- Parmak hareketi yalnızca yakındaki çalışanlarda hesaplanır, uzaktakiler basit hareket kullanır; kare hızı korunur.
- Oyuncunun kendi klavye düzeni ve oyun tuşları değişmez.

## Yazılımcılar kod yazıyor

Bugün Lodos Yazılım'ın ofislerinde geliştiriciler masada çalışır ve sürüm çıkarır; ekranlarında yazdıkları kod görünmez.

### Kod yazma

- Ekrandaki kod, basılan tuşlarla harf harf yazılır. F klavyede parmağın bastığı harf ile ekranda çıkan harf aynıdır.
- Yazarken gerçekten çalışır gibi davranırlar: durup düşünür, siler, düzeltir, satır arasında gezer, derler, hatayı okur, düzeltir.
- Kod gerçekten anlamlıdır ve o günkü işle ilgilidir: pil ölçümü, modem hattı, televizyon menüsü. Rastgele harf yığını kullanılmaz.
- Derleme sonucu ve testler kodla tutarlıdır. Sürüm günü ekranda sürüm notundaki iş görünür.
- Yakındaki kişi ekranı okuyabilir; Selim yanlarına gidip ne yaptıklarını sorabilir.
- Mola, kahve, tahta başında tartışma ve birbirinin ekranına bakma vardır.

### Yapay zekâ destekli çalışanlar

Ofiste herkes aynı biçimde çalışmaz; tarz kişiye bağlıdır ve değişmez.

| Tarz | Nasıl görünür |
|---|---|
| Elle yazan | Her satırı kendisi yazar, yardımcı kullanmaz |
| Yardımcıyla tamamlayan | Soluk renkte gelen öneriyi okur; kabul eder, değiştirir ya da siler |
| Yardımcıya görev veren | Yan panele ne istediğini yazar, gelen değişikliği satır satır inceler, dener |

- Yapay zekâ kusursuz değildir: bazen yanlış öneri verir, geliştirici fark edip düzeltir. Son karar hep insandadır.
- Hangi tarzın daha iyi olduğu söylenmez; geliştiriciler kendi aralarında bunun esprisini yapar.

### Hepsi kurgusal

- Kod düzenleyici, programlama dili, yapay zekâ yardımcısı, şirketler ve kişiler uydurmadır. Geçici adlar: düzenleyici **Çapa**, dil **Dalga**, yardımcı **Yakamoz**. Kullanılmadan önce gerçek ürün olup olmadıklarına bakılır.
- Gerçek bir ürünün adı, simgesi veya ekran düzeni taklit edilmez. Kod metinleri bizim için yazılır, başka projeden alınmaz.
- Yardımcının yanıtları oyunun içinde hazır yazılıdır; oyun gerçek bir yapay zekâ servisine ya da internete bağlanmaz.
- Programlar yerli ve GPU hızlandırmalıdır (bkz. [Uygulamalar](#uygulamalar)).

Teknik: yeni `src/coders.rs`, kod metinleri ayrı bir dosyada. Yalnızca oyuncunun yakınındaki ekranlar canlı çizilir, en çok dört; diğerleri durağan görüntü kullanır.

## Bağımsızlık yazısı

Manian'ın bağımsız ve özgün bir oyun olduğu, Rockstar Games, Take-Two veya başka bir şirketle bağlantısı ya da onların onayı bulunmadığı Türkçe ve İngilizce yazılacak. Yerleri: README, kurucu ve oyunun ana menüsü.

## Online mod

Karar (Aralık 2026): Manian'a ileride çevrimiçi bir mod eklenecek ve **hikâye modundan tamamen ayrı olacak**. Şu an kodu yazılmadı; aşağıdakiler başlangıç planıdır.

### İki mod nasıl ayrılır

| | Hikâye | Online |
|---|---|---|
| Karakter | Selim Karaca | Oyuncunun kendi oluşturduğu karakter |
| Görevler, prolog, telefon konuşmaları | Var | Yok; ortak işler ve etkinlikler var |
| Kayıt | `save/` içinde, bilgisayarda | Sunucuda, hesapla birlikte |
| Para ve eşya | Yalnız hikâyede geçer | Yalnız online'da geçer |
| Zaman ve hava | Oyuncunun oyunu belirler | Sunucu belirler, herkes için aynıdır |
| Modlar (`mods/`) | Serbest | Yalnız görünüm değiştirenler |
| Duraklatma, uyuyarak zaman atlama | Var | Yok |

Ana menüde iki ayrı giriş olur: **Hikâye** ve **Online**. Birindeki ilerleme diğerine geçmez.

### Ortak kalanlar

Harita, araçlar, fizik, silahlar, evler, laptop, telefon ve üç çizim sürücüsü ikisinde de aynıdır. Harita tohumdan üretildiği için ağdan harita gönderilmez; istemci ile sunucunun sürüm ve tohumunun aynı olması yeter.

### Aşamalar

1. **Ayırma.** `Game` ikiye bölünür: dünyanın durumu ile onu gören oyuncu. Bugün pek çok yer tek oyuncu (`me`) varsayar. Hikâye bu adımdan sonra aynen çalışmalıdır.
2. **Penceresiz sunucu.** Aynı oyun kodu çizim ve ses olmadan, sabit adımla (saniyede 30) çalışır.
3. **Yerel ağda iki oyuncu.** UDP üzerinden: istemci tuşları gönderir, sunucu sonucu belirler, istemci kendi hareketini önceden tahmin eder ve başkalarını yumuşatarak gösterir. Yürüme ve araç sürme.
4. **Çatışma ve trafik.** İsabetleri sunucu denetler. Trafik ve yayalar yalnız yakındaki oyunculara gönderilir.
5. **Kalıcılık.** Karakter oluşturma, ev, araç, para; hesap ve kayıt.
6. **İçerik.** Birlikte kargo ve hasat, yarışlar, oyuncular arası araç satışı, yazılı sohbet.
7. **Yayın.** Güvenlik, raporlama ve engelleme, sunucu bakımı.

### Hedefler

- Bir sunucuda önce 16, sonra 32 oyuncu.
- Oyuncu başına en çok 20 KB/sn indirme.
- 100 ms gecikmede yürüme ve sürüş akıcı kalmalı.
- Online açıkken de bu bilgisayarda 100 FPS.

### Güvenlik ilkeleri

- Para, eşya, hasar ve konumda son söz sunucunundur; istemciden gelen hiçbir değere doğrudan güvenilmez.
- Bağlantı şifrelidir. Parola oyunda ya da kayıt dosyasında tutulmaz.
- Sesli sohbet ilk sürümde yok; eklenirse varsayılan olarak kapalı gelir.

### Sonra karar verilecekler

- Sunucuyu kim barındıracak: biz mi, isteyen herkes mi, yoksa ikisi de mi?
- Hesap sistemi: kendi hesabımız mı, bir mağazanınki mi?
- Oyuncular birbirine her yerde mi, yalnız belirli bölgelerde mi zarar verebilecek?

### Bugünden dikkat edilecekler

- Yeni sistemler rastgeleliği `Game::rng` üzerinden almalı, saat olarak oyun zamanını kullanmalı.
- Hikâyeye özel her şey `assets/story.mn`, `film.rs` ve görev kodunda kalmalı; dünya kodu hikâyeyi bilmemeli.
