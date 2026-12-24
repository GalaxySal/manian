"""shout.py: the long goal shout. One breath of a recorded vowel is spread over seconds, period by period, on a rising pitch of its own; nothing is read out."""
import numpy as np, soundfile as sf
from scipy.signal import lfilter, butter, sosfilt, fftconvolve
from shift import track
def marks(w, r, a, b):
    hop = int(.005 * r); f = track(w, r, hop); out = []; t = int(a * r)
    while t < b * r:
        v = f[min(t // hop, len(f) - 1)] or 215; p = int(r / v); lo = max(t - p // 4, 0); t = lo + int(np.argmax(w[lo:t + p // 4 + 1])); 
        if out and t <= out[-1][0] + p // 2: t = out[-1][0] + p
        out.append((t, p)); t += p
    return out
def hold(w, r, a, b, curve, secs, seed, formant=1.04):
    M = marks(w, r, a, b); g = np.random.default_rng(seed); out = np.zeros(int((secs + .1) * r)); t = 0.; i = 0.; step = 1; n = 0; drift = 0.
    while t < secs * r:
        x = t / r; m, p = M[int(np.clip(round(i), 0, len(M) - 1))]
        # Walk to and fro through the breath with a stagger, so that no pattern is heard.
        i += step * g.uniform(.5, 1.5)
        if i >= len(M) - 1: step = -1
        if i <= 0: step = 1
        if g.random() < .06: step = -step
        drift = drift * .96 + g.normal(0, .0035); f0 = curve(x) * (1 + drift + g.normal(0, .004)); h = int(r / f0)
        s = np.arange(-h, h + 1); grain = np.interp(m + s * formant, np.arange(len(w)), w) * (.5 + .5 * np.cos(np.pi * s / (h + 1)))
        # Every other pulse a little weaker: the rasp of a throat at full voice.
        rasp = .10 + .10 * min(x, 1.5); grain *= (1 - rasp * (n % 2)) * (1 + g.normal(0, .035)); k = int(t) - h; lo = max(-k, 0); e = min(len(out) - k, len(grain)); out[k + lo:k + e] += grain[lo:e]
        t += h; n += 1
    return out[:int(secs * r)]
def join(a, b, r, ms=22):
    n = min(int(ms * r / 1000), len(a), len(b)); k = np.linspace(0, 1, n); return np.concatenate([a[:-n], a[-n:] * np.sqrt(1 - k) + b[:n] * np.sqrt(k), b[n:]])
def loud(y, r):
    hi = sosfilt(butter(2, [1300, 4200], 'bandpass', fs=r, output='sos'), y); y = y + .8 * hi; y = y / (abs(y).max() + 1e-9); return np.tanh(y * 2.1) / np.tanh(2.1)
rms = lambda x: np.sqrt((x ** 2).mean()) + 1e-9
def word(w, r, start, a, b, end, secs, top, seed):
    base = 214.; rise = min(.8, secs * .35); fall = secs - min(.55, secs * .3)
    def curve(x):
        k = np.clip(x / rise, 0, 1); k = k * k * (3 - 2 * k); d = np.clip((x - fall) / (secs - fall), 0, 1); vib = .016 * np.clip((x - .7) / .6, 0, 1) * np.sin(2 * np.pi * (5.2 + .3 * np.sin(x * 1.7)) * x)
        return (base + (top - base) * (k + .06 * np.sin(x * 2.1)) - (top - 205) * .8 * d * d) * (1 + vib)
    v = hold(w, r, a, b, curve, secs, seed); x = np.arange(len(v)) / r; v *= (.72 + .28 * np.clip(x / rise, 0, 1)) * (1 - .35 * np.clip((x - fall) / (secs - fall), 0, 1) ** 2)
    on = w[int(start * r):int((a + .02) * r)]; off = w[int((b - .02) * r):int(end * r)] * np.linspace(1, .0, int(end * r) - int((b - .02) * r)) ** .5; q = rms(w[int(a * r):int(b * r)]) / rms(v); v = v * q
    return join(join(on, v, r), off * .8, r)
CUT = {'a': ('cos_a', 1.07, 1.10, 1.24, 1.35, 1.96), 'b': ('cos_b', .77, .84, .98, 1.10, 1.86), 'd': ('cos_d', .88, .95, 1.09, 1.22, 2.01)}
if __name__ == '__main__':
    out = []
    for n, (k, (src, s, a, b, e, tail)) in enumerate(CUT.items()):
        w, r = sf.read(f'out/{src}.wav'); gap = lambda t: np.zeros(int(t * r)); top = [330, 318, 345][n]
        y = np.concatenate([word(w, r, s, a, b, e, 3.3, top, 11 + n), gap(.12), word(w, r, s, a, b, e, 1.15, top * .95, 21 + n), gap(.1), word(w, r, s, a, b, e, 1.7, top * 1.02, 31 + n), gap(.25)])
        y = np.concatenate([loud(y, r), loud(w[int(tail * r):], r)]) * .8; sf.write(f'shout_{k}.wav', y, r); out += [y, gap(1.2)]; print(k, round(len(y) / r, 1), round(float(rms(y)), 3))
    sf.write('gol_denemeleri.wav', np.concatenate(out), r)
