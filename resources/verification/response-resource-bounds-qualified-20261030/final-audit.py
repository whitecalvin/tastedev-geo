from pathlib import Path
import ast,hashlib,importlib.util,json,subprocess
ROOT=Path.cwd()
RAW=ROOT/'resources/verification/response-resource-bounds-20261030'
OUT=ROOT/'resources/verification/response-resource-bounds-qualified-20261030'
read=lambda p:json.loads(p.read_text(encoding='utf-8-sig'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
spec=importlib.util.spec_from_file_location('roadmap',ROOT/'tools/product_roadmap.py')
mod=importlib.util.module_from_spec(spec);spec.loader.exec_module(mod)
scope=read(ROOT/'docs/compatibility/product-scope.json')
units={f['id']:mod.verify_receipt(ROOT,f) for f in scope['findings']}
assert sum(v['status']=='dev_verified_bound' for v in units.values())==5,units
assert all(v['status']=='dev_verified_bound' for k,v in units.items() if k.startswith('A-')),units
assert units['C-I18N-COVERAGE']['status']=='pending'
report=read(ROOT/'docs/compatibility/product-roadmap.json')
assert not report['overallComplete']
for n,v in report['inputs'].items(): assert sha(ROOT/n)==v,n
snapshot=read(ROOT/'docs/compatibility/product-source-snapshot.json')
assert all(sha(ROOT/n)==v for n,v in snapshot['files'].items())
assert report['candidate']['samples']==242
assert sha(ROOT/report['candidate']['sourceSnapshot'])==report['candidate']['sourceSnapshotSha256']
assert '| 1 | ASSESS-OWS-001 |' in (ROOT/'docs/compatibility/product-roadmap.md').read_text(encoding='utf-8')
assert read(OUT/'checkpoint.json')['next']=='ASSESS-OWS-001'
assert all(sha(ROOT/n)==v for n,v in read(RAW/'preservation-before.json').items())
assert read(RAW/'local-process-final.json')['ownedNamedProcessesRemaining']==0
assert all(v==0 for v in read(RAW/'roadmap-gates.json').values())
assert all(v==0 for v in read(ROOT/'resources/verification/response-resource-bounds-auth-final-20261030/gates.json').values())
for args in [['git','diff','--check'],['git','diff','--cached','--check']]:
    p=subprocess.run(args,capture_output=True,text=True);assert p.returncode==0,p.stdout
new=[ROOT/n for n in ['apps/admin/lib/servers/response-errors.ts','apps/admin/lib/servers/response-spool.ts','apps/admin/lib/servers/server-response-version.ts','apps/admin/tests/response-bounds.test.ts']]
for p in list(OUT.iterdir())+new:
    if p.suffix=='.png':continue
    text=p.read_text(encoding='utf-8-sig')
    assert all(line==line.rstrip(' \t') for line in text.splitlines()),p
    assert not text.endswith('\n\n'),p
    if p.suffix=='.json':read(p)
    if p.suffix=='.py':ast.parse(text)
notes=(ROOT/'docs/releases/next.md').read_text(encoding='utf-8')
assert sum(s.startswith("## What's new [") or s=='## 이번 판에서 달라진 것' for s in notes.splitlines())==25
files=[p for p in OUT.iterdir() if p.is_file() and p.name!='final-audit.json']
files += [ROOT/n for n in ['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','apps/admin/IMPLEMENTATION_STATUS.md','docs/PRODUCT_COMPLETION_PLAN.md','docs/releases/next.md','docs/compatibility/product-roadmap.json','docs/compatibility/product-roadmap.md','docs/compatibility/product-source-snapshot.json','docs/compatibility/product-scope.json']]
result={'status':'SCOPED_DEV_VERIFIED','units':units,'adminBuildId':read(OUT/'checkpoint.json')['adminBuildId'],'verification':read(OUT/'contract-review.json')['verification'],'sourceInputs':len(snapshot['files']),'samples':242,'preservedPriorEvidence':len(read(RAW/'preservation-before.json')),'ownedProcessesRemaining':0,'next':'ASSESS-OWS-001','wholeProductComplete':False,'packageInstallationDeployment':False,'files':{p.relative_to(ROOT).as_posix():sha(p) for p in files}}
(OUT/'final-audit.json').write_bytes((json.dumps(result,ensure_ascii=False,indent=2)+'\n').encode())
print(json.dumps({k:v for k,v in result.items() if k not in ['files','units']}))
