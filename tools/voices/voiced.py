import sys,numpy as np,soundfile as sf
def voiced(p):
    w,r=sf.read(p); w=w/(abs(w).max()+1e-9); n=int(.04*r); k=v=0
    for a in range(0,len(w)-n,n//2):
        x=w[a:a+n]*np.hanning(n)
        if np.sqrt((x**2).mean())<.03: continue
        k+=1; h=np.hanning(n); q=np.correlate(h,h,'full')[n-1:]; c=np.correlate(x,x,'full')[n-1:]; c=c/c[0]/np.maximum(q/q[0],.1); v+=c[int(r/400):int(r/70)].max()>.6
    return v/max(k,1),k*.02,len(w)/r
if __name__=='__main__':
    for p in sys.argv[1:]: print(p,*[round(float(x),2) for x in voiced(p)], round(float(abs(sf.read(p)[0]).max()),2))
