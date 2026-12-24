"""studio.py model | takes | pack <zip>: fetches the voice model or the recordings into studio/, or packs the recordings for a release."""
import hashlib, sys, urllib.request, zipfile
from pathlib import Path
HERE = Path(__file__).resolve().parent
STUDIO = HERE / 'studio'
HUB = 'https://huggingface.co/ResembleAI/chatterbox/resolve/5bb1f6ee58e50c3b8d408bc82a6d3740c2db6e18/'
MODEL = {
    't3_mtl23ls_v3.safetensors': '5abca8321ede76f8e61f1cc0d19aea6c946b28871017ce8726f8a69203f05953',
    's3gen_v3.safetensors': '4a46190f3dccc2230fbb3488a930bccc925862ee68f2662433dfcfe93ce6c2cb',
    've.safetensors': 'f0921cab452fa278bc25cd23ffd59d36f816d7dc5181dd1bef9751a7fb61f63c',
    'conds.pt': '6552d70568833628ba019c6b03459e77fe71ca197d5c560cef9411bee9d87f4e',
    'grapheme_mtl_merged_expanded_v1.json': '69632f47220a788a52ce2661d096453c5655e9bf25289d89a8d832c46ee07dbf',
    'mtl_tokenizer.json': 'e7f9364e2c279b2de19f417a83624d9887532a56daec2ddddac470cc71693253',
    'tokenizer.json': 'd71e3a44eabb1784df9a68e9f95b251ecbf1a7af6a9f50835856b2ca9d8c14a5',
}
TAKES = 'https://github.com/GalaxySal/manian/releases/download/sesler-1/'
SUMS = HERE / 'takes.sha256'
LEFT_OUT = {'env', 'model', '__pycache__'}


def digest(path):
    with open(path, 'rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


def fetch(url, to, want):
    if to.exists() and digest(to) == want:
        return print('have', to.name)
    to.parent.mkdir(parents=True, exist_ok=True)
    part = to.with_name(to.name + '.part')
    done = part.stat().st_size if part.exists() else 0
    ask = urllib.request.Request(url, headers={'Range': f'bytes={done}-'} if done else {})
    with urllib.request.urlopen(ask, timeout=60) as r, open(part, 'ab' if r.status == 206 else 'wb') as f:
        while block := r.read(1 << 20):
            f.write(block)
    if digest(part) != want:
        part.unlink()
        sys.exit(f'{to.name}: the download does not match its digest, try again')
    part.replace(to)
    print('fetched', to.name)


def takes():
    want, name = SUMS.read_text(encoding='utf8').split()
    pack = STUDIO / name
    fetch(TAKES + name, pack, want)
    with zipfile.ZipFile(pack) as z:
        for item in z.infolist():
            if (STUDIO / item.filename).exists():
                continue
            z.extract(item, STUDIO)
    print('unpacked; files already there were left alone')


def pack(to):
    tops = [p for p in sorted(STUDIO.iterdir()) if p.name not in LEFT_OUT]
    files = [f for p in tops for f in ([p] if p.is_file() else sorted(p.rglob('*'))) if wanted(f)]
    with zipfile.ZipFile(to, 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for p in files:
            z.write(p, p.relative_to(STUDIO).as_posix())
    SUMS.write_text(f'{digest(to)} {to.name}\n', encoding='utf8', newline='\n')
    print(len(files), 'files', round(to.stat().st_size / 1e6, 1), 'MB')


def wanted(p):
    return p.is_file() and p.suffix in {'.wav', '.pt', '.json', '.py', '.txt'}


match sys.argv[1:]:
    case ['model']:
        for name, want in MODEL.items():
            fetch(HUB + name, STUDIO / 'model' / name, want)
    case ['takes']:
        takes()
    case ['pack', to]:
        pack(Path(to))
    case _:
        sys.exit(__doc__)
