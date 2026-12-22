import sys,soundfile as sf,numpy as np
from scipy.signal import lfilter
def look(w,r):
    n=int(.04*r); f=[]
    for a in range(0,len(w)-n,n//2):
        x=w[a:a+n]*np.hanning(n)
        if np.sqrt((x**2).mean())<.02: continue
        c=np.correlate(x,x,'full')[n-1:]; c/=c[0]+1e-9; lo,hi=int(r/400),int(r/60)
        k=lo+np.argmax(c[lo:hi]); 
        if c[k]>.45: f.append(r/k)
    # formants through linear prediction
    from scipy.linalg import solve_toeplitz
    import librosa; y=librosa.resample(w.astype('float32'),orig_sr=r,target_sr=11000); y=np.append(y[0],y[1:]-.97*y[:-1]); m=330; F=[]
    for a in range(0,len(y)-m,m//2):
        x=y[a:a+m]
        if np.sqrt((x**2).mean())<.01: continue
        x=x*np.hamming(m); c=np.correlate(x,x,'full')[m-1:]
        A=np.r_[1,-solve_toeplitz(c[:12]*(1+1e-6*(np.arange(12)==0)),c[1:13])]
        z=np.roots(A); z=z[z.imag>0]; fr=np.sort(np.angle(z)*11000/2/np.pi); bw=-np.log(abs(z))*11000/np.pi; fr=np.sort((np.angle(z)*11000/2/np.pi)[bw<400]); fr=fr[fr>200]
        if len(fr)>=4: F.append(fr[:4])
    return np.percentile(f,[10,50,90]).round(), np.median(F,0).round() if F else None, len(f)
for p in sys.argv[1:]:
    w,r=sf.read(p); print(p,round(len(w)/r,1),'s',*look(w,r))
