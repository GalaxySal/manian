import json, soundfile as sf, numpy as np
from shift import low
T={'gol':"Gol! Gol! Gooool! Muhteşem vurdu, top ağlarda! Tribünler yıkılıyor!"}
J=[]
# The liveliest first takes, raised a little, are what the second pass imitates.
for n,src,p,f,ex,cfg,seed in (('cos_1','cos_b',1.25,1.0,1.8,.3,11),('cos_2','cos_d',1.3,.97,1.6,.3,23),('cos_3','cos_a',1.3,1.0,2.0,.25,59)):
    w,r=sf.read(f'out/{src}.wav'); sf.write(f'cast/{n}_tr.wav',low(w,r,p,f),r)
    J.append(dict(id=n,lang='tr',text=T['gol'],ref=f'cast/{n}_tr.wav',ex=ex,cfg=cfg,steps=8,temp=.85,seed=seed))
json.dump(J,open('p8.json','w',encoding='utf8'),ensure_ascii=False)
