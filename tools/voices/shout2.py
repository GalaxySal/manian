"""shout2.py: the long goal shout, kept inside the commentator's own range and with his own mouth and chest: only length and melody are new."""
import sys, numpy as np, soundfile as sf
from shift import track, shift
from shout import hold, join, rms, CUT
FORM = .97
def word(w, low, r, start, a, b, end, secs, base, top, seed):
    rise = min(.7, secs * .35); fall = secs - min(.6, secs * .35)
    def curve(x):
        k = np.clip(x / rise, 0, 1); k = k * k * (3 - 2 * k); d = np.clip((x - fall) / (secs - fall), 0, 1)
        vib = .012 * np.clip((x - .8) / .6, 0, 1) * np.sin(2 * np.pi * (5 + .3 * np.sin(x * 1.7)) * x)
        return (base + (top - base) * (k + .05 * np.sin(x * 2.1)) - (top - base) * .9 * d * d) * (1 + vib)
    v = hold(w, r, a, b, curve, secs, seed, FORM); x = np.arange(len(v)) / r
    v *= (.7 + .3 * np.clip(x / rise, 0, 1)) * (1 - .4 * np.clip((x - fall) / (secs - fall), 0, 1) ** 2)
    n = lambda t: int(t * r); q = rms(low[n(a):n(b)]); v *= q / rms(v)
    off = low[n(b - .02):n(end)]; return join(join(low[n(start):n(a + .02)], v, r), off * np.linspace(1, 0, len(off)) ** .5 * .8, r)
def same_colour(y, ref, r):
    """Gives the shout the long-term colour of his speech, half way: a shout is a little brighter, but the same person."""
    n = 1024; W = np.hanning(n); av = lambda s: np.sqrt(np.mean([abs(np.fft.rfft(s[i:i + n] * W)) ** 2 for i in range(0, len(s) - n, n // 2) if rms(s[i:i + n]) > rms(s) * .4], 0)); sm = lambda m: np.convolve(np.pad(np.log(m + 1e-6), 12, 'edge'), np.hanning(25) / np.hanning(25).sum(), 'valid')
    d = sm(av(ref)) - sm(av(y)); d -= d[4:90].mean(); g = np.exp(np.clip(d * .55, -1.4, 1.2)); f = np.fft.irfft(g); f = np.roll(f, n // 2) * np.hanning(n); return np.convolve(y, f, 'same')
def make(k, base, top, seed, first=2.9):
    src, s, a, b, e, tail = CUT[k]; w, r = sf.read(f'out/{src}.wav'); low = shift(w, r, base / 215, FORM); rest = w[int(tail * r):]; gap = lambda t: np.zeros(int(t * r))
    y = np.concatenate([word(w, low, r, s, a, b, e, first, base, top, seed), gap(.13), word(w, low, r, s, a, b, e, .8, base, top * .97, seed + 1), gap(.1), word(w, low, r, s, a, b, e, 1.4, base, top * 1.02, seed + 2)])
    y = same_colour(y, rest, r); lim = lambda z: np.tanh(z / rms(z) * .24 * 1.5) / 1.5 * 1.0
    y, z = lim(y), lim(rest) * .85; return y, z, r
if __name__ == '__main__':
    out = []
    for i, (k, base, top) in enumerate([('a', 158, 212), ('b', 165, 225), ('d', 160, 218)]):
        y, z, r = make(k, base, top, 40 + i * 5); sf.write(f'sh_{k}.wav', y, r); sf.write(f'sp_{k}.wav', z, r)
        one = np.concatenate([y, np.zeros(int(.22 * r)), z]); sf.write(f'gol_{i+1}.wav', one / abs(one).max() * .85, r); out += [one, np.zeros(int(1.3 * r))]
    o = np.concatenate(out); sf.write('gol_denemeleri_2.wav', o / abs(o).max() * .85, r)
