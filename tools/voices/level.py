"""level.py in.wav out.wav [k]: draws pitch above the speaker's own middle back towards it; vocal-tract size stays."""
import sys, numpy as np, soundfile as sf
from scipy.ndimage import gaussian_filter1d
from shift import track
def level(w, r, k=.35, mid=None):
    hop = int(.005 * r); f = track(w, r, hop); v = f > 0; mid = mid or np.median(f[v])
    full = np.interp(np.arange(len(f)), np.flatnonzero(v), f[v]); full = gaussian_filter1d(full, 2)
    goal = np.where(full > mid, mid * (full / mid) ** k, full); ratio = gaussian_filter1d(goal / full, 3)
    at = lambda a, t: a[min(int(t / hop), len(a) - 1)]
    marks, t = [], 0
    while t < len(w) - 1:
        on = at(f, t) > 0; p = int(r / at(full, t)) if on else int(.008 * r)
        if on:
            a, b = max(t - p // 4, 0), min(t + p // 4 + 1, len(w)); t = a + int(np.argmax(w[a:b])) if b > a else t
        if marks and t <= marks[-1][0]: t = marks[-1][0] + p
        marks.append((t, p, on)); t += p
    pos = np.array([m[0] for m in marks]); out = np.zeros(len(w) + r); norm = np.zeros(len(w) + r); t = 0.
    while t < len(w) - 1:
        m, p, on = marks[int(np.argmin(abs(pos - t)))]; s = np.arange(-p, p + 1); h = .5 + .5 * np.cos(np.pi * s / (p + 1))
        g = np.interp(m + s, np.arange(len(w)), w, 0, 0) * h; a = int(t) - p; lo = max(-a, 0); a += lo
        out[a:a + len(g) - lo] += g[lo:]; norm[a:a + len(g) - lo] += h[lo:]
        t += p / at(ratio, t) if on else p
    y = (out / np.maximum(norm, .35))[:len(w)]; return y / (abs(y).max() + 1e-9) * .7
if __name__ == '__main__':
    w, r = sf.read(sys.argv[1]); sf.write(sys.argv[2], level(w, r, float(sys.argv[3]) if len(sys.argv) > 3 else .35), r)
