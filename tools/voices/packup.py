"""packup.py: checks every take, levels Körfez FM, writes packed/ with lines.txt, and redo.json for takes that look wrong."""
import json, os, shutil, numpy as np, soundfile as sf
from level import level
from voiced import voiced
J = json.load(open('all.json', encoding='utf8')); os.makedirs('packed', exist_ok=True); rows, redo, miss = [], [], 0
for j in J:
    p = f"final/{j['id']}.wav"
    if not os.path.exists(p): miss += 1; continue
    v, busy, total = voiced(p); n = len(j['key']); lo, hi = .02 * n + .1, .125 * n + 1.6
    if v < .3 or not lo < busy < hi: redo.append({**j, 'seed': j['seed'] + 100}); print(j['id'], round(v, 2), round(busy, 1), 'of', round(lo, 1), round(hi, 1))
    if j['id'].startswith('korfezfm'):
        w, r = sf.read(p); sf.write(f"packed/{j['id']}.wav", level(w, r, .35, 106), r)
    else: shutil.copy(p, 'packed')
    rows.append(f"{j['id']}\t{j['who']}\t{j['key']}")
open('packed/lines.txt', 'w', encoding='utf8', newline='\n').write('\n'.join(rows) + '\n'); json.dump(redo, open('redo.json', 'w', encoding='utf8'), ensure_ascii=False)
print(len(rows), 'packed', len(redo), 'to redo', miss, 'missing')
