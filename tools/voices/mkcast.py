import soundfile as sf
from cast import CAST, slug
from shift import shift
for w,(p,f,_) in CAST.items():
    for l in ('tr','en'):
        x,r=sf.read(f'try/ref_{l}.wav'); sf.write(f'cast/{slug(w)}_{l}.wav',shift(x,r,p,f),r)
