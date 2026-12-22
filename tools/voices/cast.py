"""Builds the job list from the game's own files. who: pitch, formant, exaggeration."""
import re, json, sys
G=str(__import__('pathlib').Path(__file__).resolve().parents[2])+'/'
CAST={'Selim': (0.76, 0.88, 0.4), 'Ozan': (0.82, 0.91, 0.55), 'Halil': (0.63, 0.83, 0.45), 'Rasim': (0.72, 0.83, 0.6), 'Cavit': (0.68, 0.9, 0.4), 'Varnalı': (0.62, 0.87, 0.4), 'Tahir': (0.77, 0.81, 0.6), 'Yabancı': (0.78, 0.87, 0.6), 'Taksici': (0.88, 0.85, 0.55), 'Nermin': (1.32, 1.15, 0.5), 'Leyla': (1.34, 1.15, 0.5), 'Körfez FM': (0.77, 0.92, 0.3), 'Radyo Hisar': (0.65, 0.86, 0.5), 'Gece Hattı': (1.22, 1.13, 0.3), 'Radyo Demir': (0.86, 0.89, 0.6), 'Haber': (0.68, 0.86, 0.22), 'Defne': (1.40, 1.17, 0.5), 'Muhtar': (0.66, 0.84, 0.5), 'Eczacı': (1.26, 1.13, 0.4), 'Polis': (0.78, 0.87, 0.6), 'Safiye Teyze': (1.13, 1.12, 0.5)}
L=[]
for l in open(G+'assets/story.mn',encoding='utf8'):
    l=l.strip(); q=l.split('"')[1::2]
    if l.startswith('say(') and len(q)==3: L.append(q)
    elif l.startswith('news(') and len(q)==2: L.append(['Haber']+q)
for f in ('assets/defne.mn','src/town.rs'):
    for l in open(G+f,encoding='utf8'):
        l=l.strip(); q=l.split('"')[1::2]
        if l.startswith('say(') and len(q)==3 and q[0] in CAST: assert '{' not in l, l; L.append(q)
v=open(G+'src/voice.rs',encoding='utf8').read()
pair=lambda t: re.findall(r'\["([^"]+)", "([^"]+)"\]',t)
h=pair(v[v.index('const HOSTS'):v.index('pub const ALERTS')]); a=pair(v[v.index('pub const ALERTS'):v.index('/// One decoded')])
assert len(h)==16 and len(a)==6
st=['Körfez FM','Radyo Hisar','Gece Hattı','Radyo Demir']
L+=[[st[i//4],*p] for i,p in enumerate(h)]+[['Haber',*p] for p in a]
slug=lambda s: re.sub(r'\W','',s.translate(str.maketrans('ıİöüşçğÖÜŞÇĞ','iIouscgOUSCG'))).lower()
OLD={(j['who'],j['key']):j['id'] for j in json.load(open('all_before.json',encoding='utf8'))}
jobs=[];seen=set()
for n,(who,tr,en) in enumerate(L):
    p,f,ex=CAST[who]
    for lang,t in (('tr',tr),('en',en)):
        if (who,t) in seen: continue
        seen.add((who,t)); jobs.append(dict(id=OLD.get((who,t),f'{slug(who)}_p{n:03}_{lang}'),who=who,lang=lang,key=t,text=t.replace(' FM',' ef em' if lang=='tr' else ' eff em'),seed={'Selim':21,'Safiye Teyze':11}.get(who,7),ref=f"cast/{'yabanci' if who=='Polis' else slug(who)}_{lang}.wav",ex=ex,steps=6,temp={'Haber':.5,'Selim':.55,'Safiye Teyze':.6}.get(who,.65)))
if __name__=='__main__':
    json.dump(jobs,open('all.json','w',encoding='utf8'),ensure_ascii=False)
    print(len(jobs),'lines',sum(len(j['text']) for j in jobs),'letters')
