# Mod yazımı

Oyun klasöründe `mods/` açın. İçindekiler açılışta yüklenir.

| Dosya | Etki |
|---|---|
| `*.mn` | Yeni görevler |
| `*.dll` | C ABI eklentisi |
| `people.bin`, `shots.bin` | Oyunun insan modelleri / silah sesleri yerine geçer (`people.bin` 66 kemikli olmalı ve sonunda oyuncunun saç kökleri bulunmalıdır; eski sürümün dosyası yüklenmez; `tools/bake` ile üretilir) |

DLL eklentileri oyunla aynı yetkiyle çalışır. Yalnızca güvendiğiniz eklentileri koyun.

## Betik dili

```
mission("kimlik", "Türkçe ad", "English name", "fonksiyon", i, j, ödül)

fn fonksiyon() {
  let n = 0
  while n < 3 { n = n + 1 }
  if n == 3 and money() > 100 { pay(50) } else { pay(10) }
}
```

Sayı ve metin vardır; `+` metinleri birleştirir. `let` yereldir, en üstte `let` olmadan verilen ad her fonksiyondan görünür. `#` yorumdur. Konumlar `(i, j)` harita hücresidir (0-511). Hatalar oyunda satır numarasıyla gösterilir.

| Fonksiyon | İş |
|---|---|
| `say(kişi, tr, en)` | Altyazı; bitene kadar bekler |
| `goal(tr, en)`, `note(tr, en)`, `news(tr, en)` | Hedef, bildirim, TV haberi |
| `letter(görev, kişi, tr, en)` | En üstte yazılır; görev açılınca telefona gelen mesaj |
| `goto(i, j, yarıçap)`, `drive(i, j, yarıçap)` | Oraya yürü / görev aracıyla git; aranırken tamamlanmaz |
| `car(tür, i, j, renk)` | Görev aracı: `sedan hatch classic suv coupe van pickup truck` |
| `enter()`, `leave()`, `kill_car()` | Araca binmeyi / inmeyi bekle, aracı görevden çıkar |
| `inside(yer)` | `cafe market arms clinic tailor home` içine girmeyi bekle |
| `home("door")`, `home("flat")` | Evin kapısına varmayı / daireye girmeyi bekle |
| `foe(silah, i, j, sayı)`, `clear()` | Düşman koy, hepsi yenilene kadar bekle |
| `wanted(düzey)`, `lose()` | Aranma düzeyi, kurtulmayı bekle |
| `pay(n)`, `give(silah, mermi)`, `health(n)` | Para, silah, can |
| `wait(sn)`, `timer(sn)` | Bekle, geri sayım (0 kapatır) |
| `hour(s)`, `rain(0-1)` | Saat, yağmur |
| `title(yer tr, yer en, zaman tr, zaman en)`, `credit(tr, en)`, `shot(ad)` | Prologun yazıları ve çekimleri; yalnızca oyunun açılış sahnesinde çalışır, görevlerde bir şey yapmaz |
| `money()`, `random(n)` | Para, 0 ile n-1 arası tam sayı |
| `fail(tr, en)` | Görevi bitirir |

Çalışan örnek: `examples/mods/gece_postasi.mn`.

## Eklentiler

DLL `manian_plugin` adlı fonksiyonu dışa verir. Fonksiyon bir çağrı tablosu alır (`note`, `money`, `hour`, `rain`, `vehicle`), her karede çağrılacak fonksiyonu döndürür. Yapılar ve derleme komutu: `examples/mods/clock.zig`.
