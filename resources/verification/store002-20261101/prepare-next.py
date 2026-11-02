"""Prepare next generated unit, reusing oracle bytes and verified build only."""
from pathlib import Path
import hashlib,json,shutil,tomllib
R=Path.cwd();P=Path(__file__).resolve().parent
O=R/'resources/verification/reference3-cog-current-20261101'
E=R/'resources/verification/reference3-vector-current-20261101'
E.mkdir(exist_ok=False)
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
def save(p,x):p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
assert next(x['id'] for x in read(R/'docs/compatibility/product-roadmap.json')['backlog'] if x['executable'])=='A-REFERENCE3-REVALIDATION'
a=read(P/'artifact.json');assert sha(R/a['path'])==a['sha256']
assert all(sha(R/n)==h for n,h in a['source'].items())
copied={}
scripts=['run-gates.py','measure-root.py','regression-capture-final.py','regression-native-configured-r4.py','native-matrix.mjs','contracts.mjs','workspace-run.py','workspace-capture.py','workspace-defaults.py','workspace-defaults-enabled-global.py','workspace-links.py','legacy-run.py','legacy-default-settings-root.py','reference-live.py']
for n in scripts:
 b=(O/n).read_bytes();text=b.decode('utf-8').replace('reference3-cog-current-20261101','reference3-vector-current-20261101')
 (E/n).write_text(text,encoding='utf-8',newline='\n');copied[n]={'source':str((O/n).relative_to(R)),'beforeSha256':hashlib.sha256(b).hexdigest(),'afterSha256':sha(E/n),'change':'Only evidence-directory ownership; original preserved.'}
for pattern in ['reference-*.json','workspace-reference*.json','reused-*.json']:
 for p in O.glob(pattern):
  if p.name in ['reference-process.json','reference-live.json','reference-live-shutdown.json']:continue
  if not (E/p.name).exists():shutil.copy2(p,E/p.name);copied[p.name]={'source':str(p.relative_to(R)),'sha256':sha(p),'change':'Exact immutable oracle bytes.'}
for n in ['core-equivalence.json']:
 shutil.copy2(O/n,E/n)
save(E/'bootstrap-manifest.json',{'files':copied,'scope':'Only owned new fixture state will be created. Previous result files and Native0098 receipts remain untouched.'})
save(E/'artifact-reuse.json',a)
save(E/'input-audit.json',read(P/'current-reference-binding.json'))
reuse=read(P/'preservation-reuse.json')
for p in P.iterdir():
 if p.is_file():reuse['historicalCanonicalFiles'][p.relative_to(R).as_posix()]=sha(p)
save(E/'preservation-reuse.json',reuse)
# Determine whether unchanged WFS/OWS tests have changed dependency inputs.
old=read(O/'candidate-inputs.json')['inputs']
workspace=tomllib.loads((R/'Cargo.toml').read_text(encoding='utf-8'))
packages={}
for p in (R/'crates').glob('*/Cargo.toml'):
 d=tomllib.loads(p.read_text(encoding='utf-8'));packages[d['package']['name']]=(p.parent,d)
def closure(name,seen):
 if name in seen:return
 seen.add(name);_,doc=packages[name]
 groups=[doc.get(g,{}) for g in ['dependencies','dev-dependencies','build-dependencies']]
 for target in doc.get('target',{}).values():groups += [target.get(g,{}) for g in ['dependencies','dev-dependencies','build-dependencies']]
 for group in groups:
  for key,spec in group.items():
   actual=spec.get('package',key) if isinstance(spec,dict) else key
   if actual in packages:closure(actual,seen)
components={}
for name in ['tastegeo-wfs','tastegeo-ogc-common']:
 seen=set();closure(name,seen)
 prefixes=[packages[n][0].relative_to(R).as_posix()+'/' for n in seen]
 names=[n for n in a['source'] if n in ['Cargo.toml','Cargo.lock','rust-toolchain.toml'] or any(n.startswith(prefix) for prefix in prefixes)]
 changed=[n for n in names if old.get(n)!=a['source'][n]]
 components[name]={'closure':sorted(seen),'inputs':{n:a['source'][n] for n in names},'changed':changed,'oldReceipt':str((O/'a-reference3-revalidation-receipt.json').relative_to(R))}
save(E/'component-input-review.json',components)
save(E/'checkpoint.json',{'status':'IN_PROGRESS','finding':'A-REFERENCE3-REVALIDATION','nativeSha256':a['sha256'],'lastPassed':'Current local-vector scoped468/468, lint/format/build; oracle artifact and old evidence preserved.',
 'next':'Start fixed reference and six independent actual-runtime contract groups; inspect component closure before reusing tests.','overallComplete':False,'packageInstallDeployment':False})
print(json.dumps({'next':str(E.relative_to(R)),'componentChanged':{n:x['changed'] for n,x in components.items()}}),flush=True)
