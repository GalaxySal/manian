"""say.py <jobs.json> <outdir>: jobs = [{id,lang,text,ref?,ex?,cfg?,temp?,seed?}]. Tokens first, then sound, so only one model is in memory."""
import sys, json, time, gc, os
os.environ['HF_HUB_OFFLINE'] = '1'
import types, importlib.util
_r = types.ModuleType('pkg_resources')  # dropped from setuptools; the watermarker needs this one function
_r.resource_filename = lambda mod, rel: str(__import__('pathlib').Path(importlib.util.find_spec(mod).origin).parent / rel)
sys.modules['pkg_resources'] = _r
import torch, numpy as np, soundfile as sf
from pathlib import Path
from safetensors.torch import load_file
import torch.nn.functional as F
torch.set_num_threads(2)
import ctypes; ctypes.windll.kernel32.SetPriorityClass(ctypes.c_void_p(-1), 0x40)
import chatterbox.mtl_tts as M
import chatterbox.models.tokenizers.tokenizer as Tk
Tk.ChineseCangjieConverter = lambda *a, **k: None  # Chinese only, and it downloads on its own
from chatterbox.models.t3.modules.cond_enc import T3Cond
D = Path(__file__).parent / 'model'
jobs = json.load(open(sys.argv[1], encoding='utf8')); out = Path(sys.argv[2]); out.mkdir(exist_ok=True, parents=True)
jobs = [j for j in jobs if not (out / (j['id'] + '.wav')).exists()]
def s3():
    m = M.S3Gen(); r = m.load_state_dict(load_file(D / 's3gen_v3.safetensors'), strict=False, assign=True)
    print('s3gen missing', len(r.missing_keys), r.missing_keys[:4], 'unexpected', len(r.unexpected_keys)); return m.eval()
built = M.Conditionals.load(D / 'conds.pt', map_location=torch.device('cpu'))
conds = {None: built}
refs = {j.get('ref') for j in jobs} - {None}
if refs:
    g = s3(); ve = M.VoiceEncoder(); ve.load_state_dict(load_file(D / 've.safetensors')); ve.eval()
    class Shell: pass
    h = Shell(); h.s3gen, h.ve, h.device = g, ve, 'cpu'; h.ENC_COND_LEN = M.ChatterboxMultilingualTTS.ENC_COND_LEN; h.DEC_COND_LEN = 4 * 24000
    h.t3 = Shell(); h.t3.hp = M.T3Config.multilingual()
    for r in refs:
        with torch.inference_mode(): M.ChatterboxMultilingualTTS.prepare_conditionals(h, r)
        conds[r] = h.conds
    del g, ve, h; gc.collect()
todo = [j for j in jobs if not (out / (j['id'] + '.pt')).exists()]
if todo:
    t = time.time(); t3 = M.T3(M.T3Config.multilingual()); st = load_file(D / 't3_mtl23ls_v3.safetensors')
    if 'model' in st: st = st['model'][0]
    t3.load_state_dict(st, assign=True); del st; gc.collect(); t3.eval()
    tok = M.MTLTokenizer(str(D / 'grapheme_mtl_merged_expanded_v1.json')); print('t3 ready', round(time.time() - t), flush=True)
    for j in todo:
        t = time.time(); torch.manual_seed(j.get('seed', 7)); c = conds[j.get('ref')].t3
        c = T3Cond(speaker_emb=c.speaker_emb, cond_prompt_speech_tokens=c.cond_prompt_speech_tokens, emotion_adv=j.get('ex', .5) * torch.ones(1, 1, 1))
        x = tok.text_to_tokens(M.punc_norm(j['text']), language_id=j['lang']); x = torch.cat([x, x]); x = F.pad(F.pad(x, (1, 0), value=t3.hp.start_text_token), (0, 1), value=t3.hp.stop_text_token)
        with torch.inference_mode():
            y = t3.inference(t3_cond=c, text_tokens=x, max_new_tokens=min(1000, 60 + 4 * len(j['text'])), temperature=j.get('temp', .7), cfg_weight=j.get('cfg', .5), repetition_penalty=j.get('rep', 2.0), min_p=.05, top_p=1.0)[0]
        y = M.drop_invalid_tokens(y); torch.save(y.clone(), out / (j['id'] + '.pt'))
        print(j['id'], len(y), 'tokens', round(len(y) / 25, 1), 's speech in', round(time.time() - t, 1), 's', flush=True)
    del t3; gc.collect()
g = s3(); mark = M.perth.PerthImplicitWatermarker()
for j in jobs:
    t = time.time(); torch.manual_seed(1); y = torch.load(out / (j['id'] + '.pt'))
    with torch.inference_mode(): w, _ = g.inference(speech_tokens=y, ref_dict=conds[j.get('ref')].gen, n_cfm_timesteps=j.get('steps', 10))
    w = mark.apply_watermark(w.squeeze(0).numpy(), sample_rate=24000)
    sf.write(out / (j['id'] + '.wav'), w, 24000); print(j['id'], round(len(w) / 24000, 1), 's sound in', round(time.time() - t, 1), flush=True)
