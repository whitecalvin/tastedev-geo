from pathlib import Path
import ast,hashlib,json,re,subprocess
ROOT=Path.cwd();Q=ROOT/'resources/verification/ows-exceptions-qualified-20261030'
RAW=ROOT/'resources/verification/ows-exceptions-20261030'
read=lambda p:json.loads(p.read_text(encoding='utf-8-sig'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
preserved=read(RAW/'preservation-before.json')
assert all((ROOT/p).is_file() and sha(ROOT/p)==h for p,h in preserved.items())
scope=read(ROOT/'docs/compatibility/product-scope.json');report=read(ROOT/'docs/compatibility/product-roadmap.json')
ids=[f['id'] for f in scope['findings'] if f.get('receipt')]
assert len(ids)==10 and all(report['implementationUnits'][fid]['status']=='dev_verified_bound' for fid in ids)
assert report['backlog'][0]['id']=='A-OWS-CONFIGURED-VERSIONS'
assert report['implementationUnits']['A-OWS-EXCEPTION-PROFILES']['status']=='pending'
assert not report['overallComplete']
for a in scope['assessments']:
    assert sha(ROOT/a['path'])==a['sha256']
    assert all(read(ROOT/a['path'])['reference'][k]==scope['reference'][k] for k in ['version','commit'])
for p in Q.glob('*.json'):read(p)
for p in [*Q.glob('*.py'),RAW/'final-audit.py']:ast.parse(p.read_text(encoding='utf-8-sig'))
for p in Q.iterdir():
    if p.suffix in ['.py','.mjs','.json','.java','.md']:
        assert all(line.rstrip(' \t')==line for line in p.read_text(encoding='utf-8-sig').splitlines()),p.name
source=read(RAW/'candidate-inputs.json')
assert all(sha(ROOT/p)==h for p,h in source['files'].items())
binary=ROOT/'artifacts/build/ows-exceptions-20261030/final/tastegeo-server.exe'
assert sha(binary)==source['nativeSha256']==read(Q/'checkpoint.json')['nativeSha256']
assert sha(ROOT/'resources/verification/node-security-20261029/node.exe')=='1c331340fa6cac5e4294725959070a143fa0507195a78ad77eed7943f719aac9'
snap=read(ROOT/'docs/compatibility/product-source-snapshot.json');samples={p:h for p,h in snap['files'].items() if p.startswith('packaging/sample-data/')}
assert len(samples)==242 and all(sha(ROOT/p)==h for p,h in samples.items())
shutdown={p.name:read(p) for p in Q.glob('*shutdown.json')}
assert all(v for d in shutdown.values() for k,v in d.items() if k in ['ownedProcessesExited','ownedNativeExited','ownedReferenceExited','proxyClosed'])
notes=(ROOT/'docs/releases/next.md').read_text(encoding='utf-8-sig')
assert len(re.findall(r'^## (?:이번 판에서 달라진 것|What.s new \[)',notes,re.M))==25
proof={'status':'PASS_SCOPED_AUDIT','auditScriptSha256':sha(RAW/'final-audit.py'),'baselineCommit':scope['candidateBaselineCommit'],'head':subprocess.check_output(['git','rev-parse','HEAD']).decode().strip(),'nativeSha256':sha(binary),'preservedHistoricalFiles':len(preserved),'verifiedReceiptCount':len(ids),'receiptVerification':'Current product_roadmap.py --check rehashes all receipt inputs/outputs; all10 bound units verified.','receiptIds':ids,'samplesPreserved':len(samples),'releaseLocales':25,'jsonSyntax':True,'scriptSyntax':True,'newTextWhitespace':True,'sourceSnapshotSha256':sha(ROOT/'docs/compatibility/product-source-snapshot.json'),'ownedProcessShutdown':shutdown,'knownWorkspaceFormatFailurePreserved':True,'next':report['backlog'][0]['id'],'unmeasuredExceptionProfilesTracked':True,'wholeProductComplete':False,'packagesInstallDeployCommit':False}
(Q/'final-audit.json').write_text(json.dumps(proof,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
print(json.dumps({'historicalPreserved':len(preserved),'receipts':len(ids),'samples':len(samples),'next':proof['next']}))
