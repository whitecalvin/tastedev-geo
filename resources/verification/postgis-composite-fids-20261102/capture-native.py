from pathlib import Path
import hashlib, json, shutil, subprocess, tomllib

R = Path.cwd()
E = Path(__file__).resolve().parent
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
gate = json.loads((E/'release-build-gate.json').read_text())
assert gate['exit'] == 0 and not gate['changedDuringGate']
for n,h in gate['inputs'].items():
    assert sha(R/n) == h, n
source = R/'target/release-gate/release/tastegeo-server.exe'
target = R/'artifacts/build/postgis-composite-current-20261102'/sha(source)/'tastegeo-server.exe'
target.parent.mkdir(parents=True,exist_ok=True)
if target.exists():
    assert sha(target) == sha(source), 'Conflicting immutable candidate must be preserved'
else:
    shutil.copy2(source,target)
assert sha(target) == sha(source)
record = {'path':target.relative_to(R).as_posix(),'sha256':sha(target),'bytes':target.stat().st_size,
          'source':gate['inputs'],'gateSha256':sha(E/'release-build-gate.json'),
          'baselineCommit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),
          'version':tomllib.loads((R/'Cargo.toml').read_text())['workspace']['package']['version'],
          'installerPackage':False}
pointer = E/'artifact.json'
if pointer.exists():
    previous = json.loads(pointer.read_text(encoding='utf-8'))
    previous_path = R/previous['path']
    assert previous_path.is_file() and sha(previous_path) == previous['sha256'], 'Prior candidate must remain intact'
    archived = E/('artifact-'+previous['sha256']+'.json')
    if archived.exists():
        assert archived.read_bytes() == pointer.read_bytes(), 'Conflicting candidate history'
    else:
        shutil.copy2(pointer,archived)
pointer.write_text(json.dumps(record,indent=2)+'\n',encoding='utf-8',newline='\n')
print(json.dumps({k:v for k,v in record.items() if k != 'source'}),flush=True)
