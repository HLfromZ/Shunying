"""Read-only comparison. No source trees are written or required by the build."""
from pathlib import Path
import hashlib, json, subprocess, sys, zipfile
from collections import Counter
base=Path(sys.argv[1])
releases=Path(sys.argv[2])
repo=Path(__file__).resolve().parent.parent
def git(*args): return subprocess.check_output(['git','-C',str(base),*args])
ref='835ff4ead04431a6c744a5cfde6391bef7bc270e'
assert git('rev-parse','v0.0.2^{commit}').decode().strip()==ref
def sha(b):return hashlib.sha256(b).hexdigest()
def filekey(p):
    return {'README.md':'SHUNYING.md','UPSTREAM-README.md':'README.md',
            'UPSTREAM-README_zh-CN.md':'README_zh-CN.md'}.get(p,p)
def release(v):
    with zipfile.ZipFile(releases/f'Shunying-{v}-source.zip') as z:
        return {filekey(p[9:]):z.read(p) for p in z.namelist() if p.startswith('Shunying/') and not p.endswith('/')}
old={p:git('show',ref+':'+p) for p in git('ls-tree','-r','--name-only',ref).decode().splitlines()}
ship=release('0.3.9')
versions=sorted(p.name.split('-')[1] for p in releases.glob('Shunying-*-source.zip'))
seen={}
for v in versions:
    for name in release(v): seen.setdefault(name,v)
def chunks(buf):
    lines=[''.join(s.split()) for s in buf.decode('utf-8','ignore').splitlines() if len(s.strip())>4]
    return set(zip(*(lines[i:] for i in range(5))))
lang=('.rs','.m','.h','.hlsl','.cpp','.metal')
upstream=set().union(*(chunks(data) for p,data in old.items() if p.endswith(lang)))
out=[]
for name in sorted(old.keys()|ship.keys()):
    status=('old-only' if name not in ship else 'added' if name not in old else 'same' if old[name]==ship[name] else 'mixed')
    if name in ship: assert (base/name).read_bytes()==ship[name],name
    overlaps=len(chunks(ship[name]) & upstream) if name.endswith(lang) and name in ship else 0
    out.append(dict(path=name,kind=status,first=seen.get(name),upstream=sha(old[name]) if name in old else None,
                    snapshot=sha(ship[name]) if name in ship else None,shared_runs=overlaps))
print(Counter(x['kind'] for x in out))
products={}
for kind,member in [('macOS-arm64','瞬影.app/Contents/MacOS/Shunying'),('Windows-x64','Shunying.exe')]:
    f=releases/f'Shunying-0.3.9-{kind}.zip'
    with zipfile.ZipFile(f) as z: products[kind]=dict(archive=sha(f.read_bytes()),executable=sha(z.read(member)))
print(products)
report={'base':ref,'artifacts':products,'archive':sha((releases/'Shunying-0.3.9-source.zip').read_bytes()),'files':out}
src=repo/'src'
conflicts={str(f.relative_to(repo)):len(chunks(f.read_bytes()) & upstream) for f in src.rglob('*') if f.is_file() and f.suffix in lang}
print("Review any shared runs in project:",{k:v for k,v in conflicts.items() if v})
print('Added sources requiring further review:',[(x['path'],x['shared_runs']) for x in out if x['kind']=='added' and x['shared_runs']])
if len(sys.argv)>3:Path(sys.argv[3]).write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n')

