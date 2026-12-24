# Sesler

Konuşmalar [Chatterbox Multilingual](https://huggingface.co/ResembleAI/chatterbox) (MIT) ile üretilir. Bitmiş sesler `assets/voices.bin` içindedir; oyunu derlemek için aşağıdakilerin hiçbiri gerekmez.

Yeni ses üretmek için gereken her şey `studio/` klasöründe durur. Klasör 5,4 GB olduğundan depoda yoktur, ama üç parçadan yeniden kurulur. Python 3.12 ister; komutlar bu klasörde çalıştırılır:

- `python studio.py takes`: kendi kayıtlarımızı ve seçilmiş sesleri `sesler-1` sürümünden indirir (177 MB). Var olan dosyalara dokunmaz.
- `python studio.py model`: hazır modeli sabitlenmiş sürümünden indirir (3,2 GB) ve özetlerini doğrular. Yarım kalırsa kaldığı yerden sürer.
- `python -m venv studio/env`, ardından `studio/env/Scripts/python.exe -m pip install --no-deps -r requirements.txt`: Python ortamını kurar.

Yeni kayıt eklenince `python studio.py pack manian-sesler-2.zip` paketi hazırlar ve özetini `takes.sha256` dosyasına yazar. Yeni sürümün etiketi `studio.py` içindeki `TAKES` adresine de yazılır.

Komutlar `studio/` içinden `env/Scripts/python.exe` ile çalıştırılır; `studio/all.json` oyundaki bütün cümlelerin listesidir.

- `say.py işler.json out`: üretir; bitmiş kayıtları atlar, yarım kalanı sürdürür.
- Biletçinin (aday 2) 32 cümlesi ve spikerin gol çağrısı ("Ve top ağlarda! Gol!") pakettedir. Paketteki satırlardan biri eksilirse `voice::tests::everyone_can_speak` başarısız olur.
