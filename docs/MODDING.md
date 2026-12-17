# Manian modlama rehberi

Manian üç katmanda modlanır:

1. **Dosya modları:** `mods/<kimlik>/` altındaki dosyalar oyunun `assets/` dosyalarının yerini alır.
2. **Manian Script (`.mns`):** görevler, yan işler ve olaylar için oyuna gömülü küçük bir betik dili.
3. **DLL eklentileri:** C ABI üzerinden betiklere yeni yerel (native) fonksiyonlar ekleyen yerel kod.

Örnekler `assets/examples/mods/` altındadır. Oyun bunları varsayılan olarak yüklemez. Denemek için klasörü `mods/` altına kopyalayın.

---

## 1. Mod klasörü

```
mods/
  liman_gecesi/
    mod.ini
    scripts/
      vardiya.mns
      yardimci/ortak.mns
    lang/tr.txt              (assets/lang/tr.txt dosyasını ezer)
    textures/...
```

- Klasör adı modun **kimliğidir**. Yalnızca harf, rakam, `_`, `-` ve `.` kullanılabilir. En fazla 64 karakter olabilir.
- `scripts/` altındaki bütün `.mns` dosyaları, alt klasörler de dahil, yüklenir. Betiğin adı `<kimlik>/scripts/<yol>` olur (örneğin `liman_gecesi/scripts/vardiya.mns`).
- `mod.ini` dışındaki her dosya, aynı göreli yoldaki oyun dosyasının yerine geçer.

### mod.ini

```ini
[mod]
name = Liman Gecesi
version = 1.0.0
author = Deniz K.
priority = 10
enabled = true
description = Gece vardiyası yan işi.
```

| anahtar | varsayılan | açıklama |
|---|---|---|
| `name` | klasör adı | Arayüzde görünen ad |
| `version` | `0.0.0` | Serbest metin |
| `author` | boş | |
| `priority` | `0` | Tam sayı. **Büyük olan kazanır.** |
| `enabled` | `true` | `true/false`, `1/0`, `yes/no`, `on/off`, `evet/hayır` |
| `description` | boş | Tek satır |

`;` ya da `#` ile başlayan satırlar yorumdur. `[bölüm]` başlıkları yok sayılır. Bilinmeyen anahtarlar uyarı üretir ama modu bozmaz. `mod.ini` yoksa varsayılanlar kullanılır.

### Yükleme sırası ve çakışmalar

- Modlar `priority` değerine göre küçükten büyüğe sıralanır. Eşit önceliklerde kimliğin alfabetik sırası belirleyicidir.
- Dosya ararken önce en yüksek öncelikli mod bakılır, en son `assets/` klasörü. `assets/` önce exe'nin yanında, sonra çalışma dizininde aranır.
- Aynı dosyayı birden çok etkin mod içeriyorsa bu bir **çakışmadır**. `ModManager::conflicts` her çakışma için dosya yolunu, ilgili modları ve kazananı listeler.
- `ModManager::load_order()` arayüz için sırayı verir: en yüksek öncelik başta.

Yollar her zaman göreli olmalıdır. `..`, mutlak yollar, sürücü harfleri (`C:`) ve `:` içeren yollar reddedilir. Bu yüzden bir mod oyun klasörünün dışındaki bir dosyayı okuyamaz.

---

## 2. Manian Script dili

### İlk örnek

```
// Rıhtıma yaklaşınca bir taksi çağır
let RIHTIM = vec3(-8200, 2, 6400)

fn taksi_cagir() {
    wait_until(game.player_pos().dist(RIHTIM) < 20)
    let taksi = game.spawn_vehicle("taksi", RIHTIM + vec3(8, 0, 0), 90)
    ui.notify("Taksin geldi.")
    wait 60
    game.despawn(taksi)
}

start taksi_cagir()
```

### Söz dizimi özeti

| yapı | örnek |
|---|---|
| yorum | `// satır`, `/* blok */` |
| değişken | `let hiz = 12.5` |
| atama | `hiz = 3`, `hiz += 1`, `-=`, `*=`, `/=` |
| fonksiyon | `fn topla(a, b) { return a + b }` |
| anonim fonksiyon | `let iki_kat = fn(x) { return x * 2 }` |
| koşul | `if a { } elif b { } else { }` (`else if` yazılmaz, `elif` kullanılır) |
| döngü | `while kosul { }` |
| aralık döngüsü | `for i in 0..10 { }`, `for i in 10..0 step -2 { }` |
| koleksiyon döngüsü | `for x in liste { }`, `for i, x in liste { }`, `for anahtar, deger in harita { }` |
| döngü kontrolü | `break`, `continue` |
| dönüş | `return`, `return deger` |
| bekleme | `wait 1.5`, `wait` (bir kare), `wait_until(kosul)` |
| görev | `let id = start devriye(arac)` |
| olay işleyici | `on mission_start(id) { }` |

Satır sonu deyimleri ayırır. İsterseniz `;` de kullanabilirsiniz. Bir fonksiyon çağrısının `(` işareti ya da bir indekslemenin `[` işareti, çağrılan ifadeyle **aynı satırda** olmalıdır. `return` ve `wait` için de aynısı geçerlidir: değer aynı satırda yazılmalıdır.

`start` ve `step` yalnızca bağlamlarında anahtar kelimedir, değişken adı olarak da kullanılabilirler.

### Değer türleri

| tür | örnek | not |
|---|---|---|
| `nil` | `nil` | Değer yok |
| `bool` | `true`, `false` | |
| `number` | `42`, `3.5`, `1e3`, `0xFF`, `1_000` | 64 bit kayan nokta |
| `string` | `"Kordon\n"` | Değiştirilemez, UTF-8 |
| `list` | `[1, "a", vec3()]` | Referans türü |
| `map` | `{ad: "Han", "iki kelime": 2}` | Anahtarlar metindir. Referans türüdür. |
| `vec3` | `vec3(1, 2, 3)` | Değer türü, değiştirilemez |
| `function` | `fn(x) { return x }` | Closure, dış değişkenleri yakalar |
| `handle` | oyundan gelir | Araç, kişi, işaret gibi oyun nesnelerinin kimliği |

Kaçış dizileri: `\n \t \r \0 \\ \" \{ \u{00E7}`.

**Doğruluk:** yalnızca `nil` ve `false` yanlıştır. `0` ve `""` doğrudur.

**Eşitlik:** sayılar, metinler, `bool`, `vec3` ve `handle` değerleri değere göre karşılaştırılır. Liste, harita ve fonksiyonlar kimliğe göre karşılaştırılır (aynı nesne mi?).

### İşleçler (öncelik sırasına göre, en düşük en üstte)

| işleç | açıklama |
|---|---|
| `or` | kısa devre; ilk doğru değeri döndürür |
| `and` | kısa devre; ilk yanlış değeri döndürür |
| `not` | mantıksal değil |
| `== != < <= > >=` | karşılaştırma. `<` ve benzerleri yalnızca sayı-sayı ya da metin-metin ile çalışır |
| `+ -` | toplama, çıkarma; metin içeren `+` birleştirme yapar; `liste + liste` yeni liste üretir |
| `* / %` | `%` bölenin işaretini alır (`7 % -3 == -2`); sıfıra bölme hatadır |
| `-x` | eksi |
| `f(x)  a[i]  a.b` | çağrı, indeks, alan |

`vec3` aritmetiği: `a + b`, `a - b`, `a * b` ve `a / b` bileşen bileşen çalışır. `v * 2`, `2 * v` ve `v / 2` sayıyla ölçekler. `-v` vektörü ters çevirir.

### Kapsam kuralları

- Dosyanın en üst düzeyindeki `let` ve `fn` tanımları **dosyaya özel global** değişkenlerdir. Başka dosyalar bunları görmez. Dosyalar birbiriyle olaylar üzerinden konuşur.
- Üst düzey fonksiyonlar dosya yüklenince hazır olur. Tanımlandıkları satırdan önce de çağrılabilirler.
- Fonksiyon ve blok içindeki `let` yereldir. Bir closure, yakaladığı değişkeni paylaşır. Döngü değişkenleri her turda yeniden yaratılır.
- Tanımlanmamış bir isme atama yapmak derleme hatasıdır. Bu, yazım hatalarını erkenden yakalar.
- Eksik argümanlar `nil` olur. Fazla argüman hatadır (olay işleyicileri hariç, bkz. Olaylar).

### Görevler (coroutine)

Her betik akışı bir **görev** içinde çalışır ve her görevin kendi yığını vardır.

- `wait 2.5` görevi 2.5 saniye uyutur. Kare süresindeki taşma bir sonraki beklemeden düşülür, böylece zamanlama kaymaz.
- `wait` tek başına bir kare bekler.
- `wait_until(kosul)` koşulu her kare yeniden hesaplar ve koşul doğru olunca devam eder.
- `start f(a, b)` yeni bir görev başlatır ve görev kimliğini (sayı) döndürür. Yeni görev aynı karede çalışmaya başlar.
- `stop(id)` bir görevi durdurur. `stop()` içinde bulunulan görevi bitirir. `running(id)` görevin sürüp sürmediğini söyler.
- Dosyanın üst düzey kodu da bir görevdir. Dosya yüklendikten sonraki ilk `update` çağrısında çalışır ve içinde `wait` kullanılabilir.

**Talimat bütçesi:** bir görev bir karede en fazla 20 000 komut çalıştırır. Bütçe aşılırsa görev otomatik olarak bir sonraki kareye bırakılır, oyun donmaz. Bir görev `wait` kullanmadan 2 000 000 komut çalıştırırsa sonsuz döngü kabul edilir, durdurulur ve dosya/satır bilgisiyle hata raporlanır.

```
fn sayac() {
    let n = 0
    while true {
        n += 1
        ui.hint(fmt("{} saniye", n))
        wait 1
    }
}
let id = start sayac()
```

### Olaylar

```
on mission_start(id, baslik) {
    ui.notify("Görev başladı: " + baslik)
}

on wanted_changed(seviye) {
    if seviye >= 3 {
        emit("yardim_cagir", game.player_pos())
    }
}
```

- `on ad(parametreler) { }` yalnızca dosyanın üst düzeyinde yazılabilir.
- Olay her tetiklendiğinde, o olayı dinleyen **her dosyadaki** işleyici yeni bir görev olarak başlar. İşleyici içinde `wait` kullanılabilir.
- Fazla argümanlar sessizce atılır, eksik olanlar `nil` olur.
- `emit("ad", arg...)` betikten olay yayınlar. Olay aynı karede dağıtılır.

Oyunun yayınlaması önerilen olaylar:

| olay | argümanlar |
|---|---|
| `game_start` | |
| `save_loaded` | |
| `mission_start` | `id, baslik` |
| `mission_end` | `id, basarili` |
| `player_enter_vehicle` | `arac` |
| `player_exit_vehicle` | `arac` |
| `wanted_changed` | `seviye` |
| `zone_enter` / `zone_exit` | `bolge_adi` |
| `hour_changed` | `saat` |
| `player_death` | |

Her kare çalışan bir `tick` olayı yoktur. Sürekli iş için `while true { ...; wait }` döngüsü kurun. Bu, her kare yeni görev yaratmaktan çok daha ucuzdur.

### Standart kütüphane

**Genel**

| fonksiyon | açıklama |
|---|---|
| `print(...)` | Günlüğe yazar |
| `len(x)` | Metin uzunluğu (karakter), liste ya da harita eleman sayısı, vektör boyu |
| `type(x)` | `"nil"`, `"bool"`, `"number"`, `"string"`, `"list"`, `"map"`, `"vec3"`, `"function"`, `"handle"` |
| `tostr(x)`, `tonum(x)` | Dönüşüm. `tonum` başarısız olursa `nil` döner |
| `vec3(x, y, z)` | Eksik bileşenler 0 olur |
| `fmt(bicim, ...)` | `{}` değeri yazar, `{:.2}` iki ondalık basamak verir, `{{` ve `}}` süslü parantez üretir |
| `time()` | Betik saatini saniye olarak döndürür |
| `start`, `stop(id)`, `running(id)`, `emit(ad, ...)` | Bkz. görevler ve olaylar |

**math**: `sin cos tan asin acos atan atan2(y, x) sqrt pow(x, y) exp log(x[, taban]) abs sign min(...) max(...) clamp(x, lo, hi) floor ceil round lerp(a, b, t) rad deg dist(a, b)`. Rastgele sayı için `random()` [0,1) aralığını, `random(n)` [0,n) aralığını, `random(a, b)` [a,b) aralığını verir. `random_int(a, b)` iki uç dahil bir tam sayı döndürür. `seed(n)` üreteci tohumlar; aynı tohum aynı diziyi verir. Sabitler: `math.pi`, `math.tau`, `math.inf`.

**string** (metot olarak):

| metot | açıklama |
|---|---|
| `s.len()` | Karakter sayısı |
| `s.upper()`, `s.lower()`, `s.trim()` | |
| `s.sub(bas[, son])` | Karakter aralığı, son dahil değil. Negatif indeksler sondan sayar |
| `s.find(t)` | Bulunan konum ya da `nil` |
| `s.contains(t)`, `s.starts_with(t)`, `s.ends_with(t)` | |
| `s.split(ayrac)`, `s.replace(a, b)`, `s.repeat(n)` | |
| `s.format(...)` | `fmt(s, ...)` ile aynı |

**list**: `push(...) pop() insert(i, x) remove(i) clear() len() contains(x) index_of(x) first() last() join(ayrac) slice(a[, b]) copy() reverse() sort()`. İndeks `l[0]` ile başlar. `l[-1]` son elemandır. Aralık dışı indeks hatadır.

**map**: `m.ad` ya da `m["ad"]` ile okunur ve yazılır. Olmayan anahtar `nil` döner. Metotlar: `keys() values() has(k) get(k[, varsayilan]) remove(k) clear() len() copy()`. Döngüde anahtarlar alfabetik sırayla gelir. Haritada fonksiyon tutan bir alan `m.alan(...)` biçiminde çağrılabilir.

**vec3**: `v.x v.y v.z`, `v[0..2]`, `len() dist(w) normalize() dot(w) cross(w) lerp(w, t) with_y(y)`.

**number**: `n.floor() n.round() n.abs() n.fmt(basamak)`.

### Hatalar

Derleme ve çalışma hataları dosya ve satır bilgisi taşır:

```
liman_gecesi/scripts/vardiya.mns:42: list index 5 out of range (len 3) (in vardiya, called from bekci:61)
```

Hata alan görev durur, diğer görevler çalışmaya devam eder. Oyun hataları `ScriptEngine::take_errors()` ile toplayıp konsolda gösterir.

---

## 3. Oyun API'si (host fonksiyonları)

Noktalı bir isim, örneğin `game.spawn_vehicle(...)`, ilk parçası betikte bir değişken değilse oyuna giden bir çağrıdır. Oyun bunu `ScriptHost::call("game.spawn_vehicle", args)` olarak alır. Önce DLL eklentilerinin kaydettiği isimlere bakılır, sonra oyuna sorulur.

Kurallar:

- Ad alanları küçük harf ve `_` ile yazılır: `game.`, `player.`, `vehicle.`, `world.`, `ui.`, `mission.`, `police.`, `economy.`
- Oyun nesneleri `handle` olarak döner. Bir handle'ı yalnızca saklayın ve geri verin.
- Konumlar metre cinsinden `vec3` değeridir. Y yukarıyı gösterir. Açılar derecedir.
- Oyun bir çağrıyı reddederse betik `ad: neden` biçiminde bir çalışma hatası alır.
- **Dikkat:** `game` adında bir betik değişkeni tanımlarsanız `game.x()` artık o değişkenin metodu sayılır.

`math.*` fonksiyonları dile gömülüdür, oyuna gitmez.

Örnek mod betiklerinin kullandığı adlar şunlardır: `game.hour()`, `game.player_pos()`, `game.spawn_vehicle(model, konum, yon)`, `game.despawn(h)`, `world.add_marker(konum, tur)`, `world.remove_marker(h)`, `player.add_money(miktar)`, `ui.notify(metin)`, `ui.hint(metin)`.

### Motor tarafı (Rust)

```rust
let mut scripts = ScriptEngine::new();
let mods = ModManager::scan(Path::new("mods"));
mods.apply(&mut vfs);
scripts.load_vfs_dir(&vfs, "scripts");
scripts.load_mods(&mods);
plugins.load_dir(Path::new("plugins"));

// her kare
plugins.update(dt);
plugins.sync(&mut scripts);
scripts.update(dt, &mut game_host);
for e in scripts.take_errors() { console.push(e.to_string()); }

// olay
scripts.fire_event("mission_start", &[Value::Num(3.0), Value::str("Rıhtım")]);

// sıcak yeniden yükleme: yeni kod derlenmezse eski sürüm çalışmaya devam eder
scripts.reload("liman_gecesi/scripts/vardiya.mns", &yeni_kaynak)?;
```

`reload` önce yeni kaynağı derler. Derleme başarılı olursa o dosyanın bütün görevlerini durdurur, globallerini sıfırlar, fonksiyonları ve işleyicileri yenileriyle değiştirir ve üst düzey kodu yeniden çalıştırır. Diğer dosyalar etkilenmez.

`ScriptEngine::call(dosya, fonksiyon, args, host)` bir fonksiyonu eşzamanlı çalıştırıp sonucunu döndürür. Fonksiyon `wait` kullanırsa hata verir. Böyle fonksiyonları `start` ile başlatın.

---

## 4. DLL eklentileri

Eklenti, aşağıdaki fonksiyonları dışa aktaran bir Windows DLL'idir:

| sembol | zorunlu | açıklama |
|---|---|---|
| `int32_t manian_plugin_init(const PluginApi *api)` | evet | 0 dışında bir değer dönerse eklenti boşaltılır |
| `void manian_plugin_update(float dt)` | hayır | Her kare ana iş parçacığında çağrılır |
| `void manian_plugin_shutdown(void)` | hayır | Oyun kapanırken çağrılır |

### ABI (sürüm 1)

```c
#include <stdint.h>

#define MANIAN_PLUGIN_API_VERSION 1
enum { PV_NIL, PV_BOOL, PV_NUM, PV_STR, PV_VEC3, PV_HANDLE };

typedef struct PluginValue {        /* 48 bayt */
    uint32_t kind;                  /* PV_* */
    uint32_t reserved;              /* 0 */
    double x, y, z;                 /* PV_NUM: x, PV_BOOL: x != 0, PV_VEC3: x y z */
    const char *str;                /* PV_STR: NUL ile biten UTF-8 */
    uint64_t handle;                /* PV_HANDLE */
} PluginValue;

typedef int32_t (*PluginNativeFn)(const PluginValue *args, uint32_t argc, PluginValue *out);

typedef struct PluginApi {
    uint32_t version;               /* MANIAN_PLUGIN_API_VERSION */
    uint32_t size;                  /* sizeof(PluginApi); yeni alanlar sona eklenir */
    void    (*log)(const char *msg);
    int32_t (*register_native)(const char *name, PluginNativeFn f);
    int32_t (*fire_event)(const char *name, const PluginValue *args, uint32_t argc);
} PluginApi;
```

Kurallar:

- **İsimler:** `register_native` adı küçük harf, rakam, `_` ve en az bir `.` içermelidir. En fazla 64 karakter olabilir (`ornek.mesafe_km` gibi). Geçersiz ad `-2`, NULL argüman `-1` döndürür. Aynı adla ikinci kayıt öncekinin yerine geçer.
- **Dönüş değeri:** native fonksiyon başarıda `0` döndürür ve sonucu `*out` içine yazar. `out` çağrıdan önce `PV_NIL` ile doldurulur. `0` dışındaki dönüş betikte hata olur. Bu durumda `out` bir `PV_STR` ise hata mesajı olarak kullanılır.
- **Metinlerin ömrü:** `args[i].str` yalnızca çağrı sürerken geçerlidir. `out->str` için statik bir tampon kullanın. Motor metni çağrı biter bitmez kopyalar.
- **İş parçacığı:** bütün API çağrıları `init`, `update` ya da bir native çağrısının içinden, ana iş parçacığında yapılmalıdır.
- `fire_event` olayı kuyruğa koyar. Olay, oyunun bir sonraki `sync` adımında betiklere dağıtılır. Kuyruk en fazla 1024 olay alır, dolarsa `-2` döner.
- Liste, harita ve fonksiyon değerleri eklentiye geçirilemez. Betik bunu denerse hata alır.
- Eklenti boşaltıldıktan sonra native fonksiyonları çağıran betikler `plugin is unloaded` hatası alır, çökme olmaz.

### Örnek eklenti

Tam kaynak `assets/examples/mods/eklenti_ornegi/eklenti/ornek_eklenti.c` dosyasındadır:

```c
static const PluginApi *api;
static char reply[256];

static int32_t selam(const PluginValue *a, uint32_t n, PluginValue *out) {
    const char *ad = (n > 0 && a[0].kind == PV_STR && a[0].str) ? a[0].str : "yabanci";
    snprintf(reply, sizeof reply, "Merhaba %s, liman seni bekliyor.", ad);
    out->kind = PV_STR;
    out->str = reply;
    return 0;
}

__declspec(dllexport) int32_t manian_plugin_init(const PluginApi *a) {
    if (!a || a->version != MANIAN_PLUGIN_API_VERSION || a->size < sizeof(PluginApi)) return -1;
    api = a;
    api->register_native("ornek.selam", selam);
    api->log("ornek_eklenti yuklendi");
    return 0;
}
```

Derleme:

```
zig cc -shared -O2 -target x86_64-windows-gnu ornek_eklenti.c -o ornek_eklenti.dll
cl /LD /O2 ornek_eklenti.c          (MSVC)
```

Betikten kullanım:

```
on eklenti_hazir(surum) {
    ui.notify(ornek.selam("yolcu"))
}
```

---

## 5. Sınırlar

| sınır | değer |
|---|---|
| Görev başına kare bütçesi | 20 000 komut |
| `wait` olmadan en fazla | 2 000 000 komut |
| Eşzamanlı görev | 4096 |
| Özyineleme derinliği | 200 çağrı |
| Fonksiyon başına yerel değişken | 240 |
| İç içe yapı derinliği | 96 |
| Fonksiyon parametresi / çağrı argümanı | 32 / 64 |
| Metin uzunluğu | 1 MiB |
| Liste uzunluğu | 1 048 576 |
| Kare başına `emit` | 1024 |
| Mod sayısı | 512 |
