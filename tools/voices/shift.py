"""shift.py in.wav out.wav pitch formant [tilt]: pitch-synchronous grains; pitch and vocal-tract size move separately."""
import sys, numpy as np, soundfile as sf
from scipy.signal import medfilt, lfilter
def track(w, r, hop):
    n = int(.04 * r); out = []
    for a in range(0, len(w), hop):
        x = w[max(a - n // 2, 0):a + n // 2]; x = np.pad(x, (0, n - len(x))) * np.hanning(n)
        if np.sqrt((x ** 2).mean()) < .008: out.append(0); continue
        c = np.correlate(x, x, 'full')[n - 1:]; c = c / (c[0] + 1e-9); lo, hi = int(r / 400), int(r / 75); k = lo + np.argmax(c[lo:hi])
        out.append(r / k if c[k] > .4 else 0)
    return medfilt(np.array(out, float), 5)
def shift(w, r, pitch, formant):
    hop = int(.005 * r); f = track(w, r, hop); f0 = lambda t: f[min(int(t / hop), len(f) - 1)]
    marks, t = [], 0
    while t < len(w) - 1:
        v = f0(t); p = int(r / v) if v else int(.008 * r)
        if v:
            a, b = max(t - p // 4, 0), min(t + p // 4 + 1, len(w)); t = a + int(np.argmax(w[a:b])) if b > a else t
        if marks and t <= marks[-1][0]: t = marks[-1][0] + p
        marks.append((t, p, v > 0)); t += p
    at = np.array([m[0] for m in marks]); out = np.zeros(len(w) + r); norm = np.zeros(len(w) + r); t = 0.
    while t < len(w) - 1:
        m, p, v = marks[int(np.argmin(abs(at - t)))]; h = p
        k = formant; n = int(h / k); s = np.arange(-n, n + 1); g = np.interp(m + s * k, np.arange(len(w)), w, 0, 0) * (0.5 + 0.5 * np.cos(np.pi * s / (n + 1)))
        a = int(t) - n; lo = max(-a, 0); g = g[lo:]; a += lo; out[a:a + len(g)] += g; norm[a:a + len(g)] += (0.5 + 0.5 * np.cos(np.pi * s / (n + 1)))[lo:]
        t += p / pitch if v else p
    out = (out / np.maximum(norm, .35))[:len(w)]
    return out / (abs(out).max() + 1e-9) * .7
def low(w, r, pitch, formant):
    """Moves the flattened voice with a phase vocoder, then puts its rescaled envelope back: no gaps between pulses."""
    import librosa
    n, hop = 1024, 128; L = int(r / 420); k = np.arange(n // 2 + 1)
    def envelope(m):
        c = np.fft.irfft(np.log(m + 1e-6), axis=0); c[L:-L] = 0; return np.exp(np.fft.rfft(c, axis=0).real)
    W = librosa.stft(w, n_fft=n, hop_length=hop); env = envelope(abs(W))
    flat = librosa.istft(W / env, hop_length=hop, length=len(w))
    y = librosa.effects.pitch_shift(flat.astype('float32'), sr=r, n_steps=12 * np.log2(pitch), n_fft=2048, hop_length=256, res_type='soxr_hq')
    Y = librosa.stft(y, n_fft=n, hop_length=hop); e2 = np.stack([np.interp(k / formant, k, env[:, i]) for i in range(env.shape[1])], 1); T = min(Y.shape[1], e2.shape[1])
    top = np.clip((11000 - k * r / n) / 1500, 0, 1)[:, None]
    o = librosa.istft(Y[:, :T] / np.maximum(envelope(abs(Y[:, :T])), .05) * e2[:, :T] * top, hop_length=hop, length=len(w))
    return o / abs(o).max() * .7
if __name__ == '__main__':
    w, r = sf.read(sys.argv[1]); y = shift(w, r, float(sys.argv[3]), float(sys.argv[4]))
    sf.write(sys.argv[2], y, r)
