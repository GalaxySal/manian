# Yol planı

Bu belge ileride yapılacak büyük işleri anlatır. Bilinen küçük eksikler [EKSIKLER.md](EKSIKLER.md) içindedir.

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
