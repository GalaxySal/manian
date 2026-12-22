import json, soundfile as sf
from shift import shift
x,r=sf.read('try/ref_en.wav'); sf.write('cast/biletci_2_en.wav',shift(x,r,1.36,1.16),r)
C=["Lodosspor","Rıhtım Kordelya","Taşhisar Burçları","Bağyolu 1924","Demirkent Ocakspor","Köprübaşı Gençlik"]
L=[["Biletiniz tamam. Kapılar iki yanımda, iyi seyirler.","Your ticket's fine. The gates are on either side of me, enjoy it."],["Hoş geldiniz. Bugün maç yok ama forma satıyoruz.","Welcome. No match today, but we have shirts."],["Buyurun biletiniz. İstediğiniz yere geçebilirsiniz.","Here's your ticket. Stand wherever you like."],["Güle güle giyin, yakıştı.","Wear it well, it suits you."]]
for c in C:
    for a,b in (("20.00","eight"),("17.00","five")): L.append([f"Hoş geldiniz. Bugün {c} evinde oynuyor, maç saat {a}'de.",f"Welcome. {c} are at home today, kick-off at {b}."])
J=[]
for n,p in enumerate(L):
    for lang,t,who in (('tr',p[0],'Biletçi'),('en',p[1],'Ticket clerk')):
        s=t.replace("20.00'de","yirmide").replace("17.00'de","on yedide").replace("1924","bin dokuz yüz yirmi dört" if lang=='tr' else "nineteen twenty-four")
        J.append(dict(id=f'biletci_c{n:02}_{lang}',who=who,lang=lang,key=t,text=s,seed=29,ref=f'cast/biletci_2_{lang}.wav',ex=.55,steps=6,temp=.65))
json.dump(J,open('p7.json','w',encoding='utf8'),ensure_ascii=False); print(len(J))
