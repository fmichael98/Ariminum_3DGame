set -x
exec > >(tee guarda.log) 2>&1
rustup toolchain install 1.100.1 --profile minimal; rustup default 1.100.1
cargo new --lib prova; cd prova
cargo add rapier3d --features enhanced-determinism
cargo tree -e normal > ../albero.txt 2>&1
time cargo build 2>&1 | tail -5
cargo metadata --format-version 1 > ../meta.json
python3 - <<'P'
import json
for p in json.load(open('../meta.json'))['packages']: print(p['name'],p['version'],p['license'],p['manifest_path'])
P
mkdir -p ../firme
python3 - <<'P'
import json,os,re,shutil
for p in json.load(open('../meta.json'))['packages']:
    if p['name'] not in ('rapier3d','parry3d','glamx','glam'): continue
    root=os.path.dirname(p['manifest_path']); print(root, os.listdir(root))
    shutil.copy(p['manifest_path'], f"../firme/{p['name']}.toml")
    for f in os.listdir(root):
        if f.startswith('LICENSE'): shutil.copy(os.path.join(root,f), f"../firme/{p['name']}-{f}")
    if p['name']=='glam': continue
    out=open(f"../firme/{p['name']}.txt",'w')
    src=os.path.dirname(next(t for t in p['targets'] if 'lib' in t['kind'])['src_path'])
    for d,_,fs in os.walk(src):
        for f in sorted(fs):
            if not f.endswith('.rs'): continue
            path=os.path.join(d,f); lines=open(path).read().split('\n'); i=0
            while i<len(lines):
                l=lines[i]
                if re.match(r'\s*(pub (const |unsafe )*(fn|struct|enum|type|trait|const|static)|impl\b|const [A-Z])',l):
                    sig=l
                    while not re.search(r'[{;]\s*(//.*)?$',sig) and i+1<len(lines): i+=1; sig+=' '+lines[i].strip()
                    out.write(f"{os.path.relpath(path,src)}:{i+1}: {sig.strip()}\n")
                i+=1
P
rm -f ../meta.json; ls -la ../firme
cd prova
R=$(cargo metadata --format-version 1 | python3 -c "import json,sys,os; print({p['name']:os.path.dirname(p['manifest_path']) for p in json.load(sys.stdin)['packages']}['rapier3d'])")
P=$(cargo metadata --format-version 1 | python3 -c "import json,sys,os; print({p['name']:os.path.dirname(p['manifest_path']) for p in json.load(sys.stdin)['packages']}['parry3d'])")
( sed -n 55,175p $R/src/pipeline/physics_world.rs; sed -n 100,330p $R/src/dynamics/integration_parameters.rs ) > ../campi.txt
sed -n 455,620p $P/src/shape/trimesh.rs >> ../campi.txt
