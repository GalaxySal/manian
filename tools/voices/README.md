# Sesler

Konuşmalar Chatterbox Multilingual ile üretilir. Model, Python ortamı, seçilmiş sesler ve tüm kayıtlar `studio/` klasöründedir. 5,4 GB olduğu için depoya girmez; formattan önce bu klasör ayrıca yedeklenmelidir. Bitmiş sesler `assets/voices.bin` içindedir.

Komutlar `studio/` içinden `env/Scripts/python.exe` ile çalıştırılır; `studio/all.json` oyundaki bütün cümlelerin listesidir.

- `say.py işler.json out`: üretir; bitmiş kayıtları atlar, yarım kalanı sürdürür.
- Biletçinin (aday 2) 32 cümlesi ve spikerin gol çağrısı ("Ve top ağlarda! Gol!") pakettedir. Paketteki satırlardan biri eksilirse `voice::tests::everyone_can_speak` başarısız olur.
