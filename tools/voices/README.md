# Sesler

Konuşmalar Chatterbox Multilingual ile üretilir. Model (`model/`) ve Python ortamı (`env/`) depoda yoktur; yeniden kurulmalıdır. Bitmiş sesler `assets/voices.bin` içindedir.

- `say.py işler.json out`: üretir; bitmiş kayıtları atlar, yarım kalanı sürdürür.
- `p7.json`: biletçinin (aday 2) 32 cümlesi. 20 tanesinin ilk aşaması `out/*.pt` içinde hazır, ses dosyaları henüz yok.
- `mk8.py`: coşkulu spiker için ikinci tur. Gol kelimesi okunmamalı; uzun ve yükselen ayrı bir bağırış olarak kaydedilmeli. Önce örnek dinletilir.
- Biletçinin kayıtları pakete girene kadar `voice::tests::everyone_can_speak` başarısız olur.
