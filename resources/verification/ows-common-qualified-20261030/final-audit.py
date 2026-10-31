from pathlib import Path
import ast,hashlib,json,subprocess
ROOT=Path.cwd();RAW=ROOT/'resources/verification/ows-common-20261030';OUT=ROOT/'resources/verification/ows-common-qualified-20261030'
read=lambda p:json.loads(p.read_text(encoding='utf-8-sig'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
scope=read(ROOT/'docs/compatibility/product-scope.json');cache={};units={}
for f in scope['findings']:
    if not f.get('receipt'):continue
    record=read(ROOT/f['receipt']);assert record['findingId']==f['id']
    for n,v in {**record['inputs'],**record['outputs']}.items():
        if n not in cache:cache[n]=sha(ROOT/n)
        assert cache[n]==v,(f['id'],n)
    required={'live-http','admin-tests','admin-lint','admin-production-build',*f.get('requiredGates',[])}
    assert required<={g['name'] for g in record['gates'] if g.get('exit')==0},f['id']
    units[f['id']]='dev_verified_bound'
assert len(units)==7
report=read(ROOT/'docs/compatibility/product-roadmap.json');assert not report['overallComplete']
for n,v in report['inputs'].items():assert sha(ROOT/n)==v,n
snapshot=read(ROOT/'docs/compatibility/product-source-snapshot.json')
assert all(sha(ROOT/n)==v for n,v in snapshot['files'].items())
assert report['candidate']['samples']==242
assert sha(ROOT/report['candidate']['sourceSnapshot'])==report['candidate']['sourceSnapshotSha256']
for a in scope['assessments']:assert sha(ROOT/a['path'])==a['sha256'],a['id']
assert '| 1 | A-OWS-VERSION-NEGOTIATION |' in (ROOT/'docs/compatibility/product-roadmap.md').read_text(encoding='utf-8')
assert read(OUT/'checkpoint.json')['next']=='A-OWS-VERSION-NEGOTIATION'
review=read(OUT/'contract-review.json');contracts={c['id']:c for c in review['contracts']}
assert len(contracts['OWS-VERSION-PRECEDENCE']['cases'])==9
assert len(contracts['OWS-EXCEPTION-ADAPTER']['cases'])==11
assert len(read(OUT/'differences.json')['fixed'])==17 and not read(OUT/'differences.json')['regressions']
assert read(RAW/'local-process-final.json')['ownedNamedProcessesRemaining']==0
assert all(v==0 for v in read(RAW/'roadmap-gates.json').values())
before=read(RAW/'preservation-before.json')
allowed={'.gitattributes','.gitignore','crates/tastegeo-ogc-common/src/lib.rs','crates/tastegeo-server/src/lib.rs',
  'IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','apps/admin/IMPLEMENTATION_STATUS.md','docs/PRODUCT_COMPLETION_PLAN.md',
  'docs/releases/next.md','docs/compatibility/product-scope.json','docs/compatibility/product-roadmap.json','docs/compatibility/product-roadmap.md','docs/compatibility/product-source-snapshot.json'}
unexpected=[n for n,v in before.items() if n not in allowed and (not (ROOT/n).is_file() or sha(ROOT/n)!=v)]
assert not unexpected,unexpected
for command in [['git','diff','--check'],['git','diff','--cached','--check']]:
    result=subprocess.run(command,capture_output=True,text=True);assert result.returncode==0,result.stdout
for p in OUT.iterdir():
    if p.suffix in ['.png','.zip']:continue
    text=p.read_text(encoding='utf-8-sig')
    assert not text.endswith('\n\n') and all(s==s.rstrip(' \t') for s in text.splitlines()),p
    if p.suffix=='.json':read(p)
    if p.suffix=='.py':ast.parse(text)
release=(ROOT/'docs/releases/next.md').read_text(encoding='utf-8')
assert sum(s.startswith("## What's new [") or s=='## 이번 판에서 달라진 것' for s in release.splitlines())==25
for name in ['release-notes.py','release-wcs-notes.py']:
    tree=ast.parse((OUT/name).read_text(encoding='utf-8'))
    notes=next(ast.literal_eval(n.value) for n in tree.body if isinstance(n,ast.Assign) and isinstance(n.value,ast.Dict))
    assert len(notes)==25 and all(text in release for text in notes.values())
files=[p for p in OUT.iterdir() if p.is_file() and p.name!='final-audit.json']
files += [ROOT/n for n in sorted(allowed) if (ROOT/n).is_file()]
audit={'status':'SCOPED_DEV_VERIFIED_WITH_BASELINE_FORMAT_FAILURE','units':units,
  'baselineCommit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),
  'nativeSha256':read(OUT/'checkpoint.json')['nativeSha256'],'adminBuildId':read(OUT/'checkpoint.json')['adminBuildId'],
  'verification':review['verification'],'sourceInputs':len(snapshot['files']),'samples':242,
  'preexistingFilesPreservedOutsideDeclaredChanges':len(before)-sum(n in allowed for n in before),
  'workspaceFormat':'FAIL: unchanged catalog_visibility.rs; changed files PASS',
  'next':'A-OWS-VERSION-NEGOTIATION','wholeProductComplete':False,'packageInstallationDeployment':False,
  'files':{p.relative_to(ROOT).as_posix():sha(p) for p in files}}
(OUT/'final-audit.json').write_bytes((json.dumps(audit,ensure_ascii=False,indent=2)+'\n').encode())
print(json.dumps({k:v for k,v in audit.items() if k not in ['files','units']}))
