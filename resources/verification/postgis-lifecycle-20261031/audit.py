from pathlib import Path
import hashlib,json,re,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def load(p):return json.loads(p.read_text(encoding='utf-8'))
receipt=load(E/'a-postgis-connection-lifecycle-receipt.json');count=0
for group in ['inputs','outputs']:
    for n,h in receipt[group].items():assert sha(R/n)==h,(group,n);count+=1
binding=receipt['reference'];assert sha(R/binding['binding'])==binding['bindingSha256']
reuse=load(E/'preservation-reuse.json')
for n,h in reuse['historicalCanonicalFiles'].items():assert sha(R/n)==h,n
raw=load(E/'raw-evidence-manifest.json');assert sha(E/'raw-evidence.zip')==raw['archiveSha256']
with zipfile.ZipFile(E/'raw-evidence.zip') as z:
    assert z.testzip() is None
    for n,h in raw['entries'].items():assert hashlib.sha256(z.read(n)).hexdigest()==h,n
snapshot=load(R/'docs/compatibility/product-source-snapshot.json')
for n,h in snapshot['files'].items():assert sha(R/n)==h,n
report=load(R/'docs/compatibility/product-roadmap.json');unit=report['implementationUnits']['A-POSTGIS-CONNECTION-LIFECYCLE'];assert unit['status']=='dev_verified_bound',unit
next_unit=next(x['id'] for x in report['backlog'] if x['executable']);assert next_unit=='A-REFERENCE3-REVALIDATION';assert load(E/'checkpoint.json')['next']==next_unit
langs=load(R/'resources/verification/store-contract-20261031/release-languages.json')['languages'];notes=(R/'docs/releases/next.md').read_text(encoding='utf-8');assert '## 이번 판에서 달라진 것' in notes
assert set(re.findall(r"## What's new \[([^]]+)\]",notes))==set(langs)-{'ko'}
for name in ['candidate-shutdown.json','tls-http-shutdown.json']:assert load(E/name)['ownedNativeExited']
for name in ['reference-live-shutdown.json','reference-tls-live-shutdown.json']:assert load(E/name)['ownedReferenceExited']
assert load(E/'owned-shutdown.json')['ownedPostgisStopped']
names=subprocess.check_output(['git','ls-files','--modified','--others','--exclude-standard'],text=True).splitlines();bad=[]
for n in names:
    p=R/n
    if not p.is_file() or p.suffix in ['.zip','.bin']:continue
    try:text=p.read_text(encoding='utf-8')
    except UnicodeDecodeError:continue
    bad.extend((n,i) for i,s in enumerate(text.splitlines(),1) if s.endswith((' ','\t')))
assert not bad,bad[:20]
public=[n for n in names if n.startswith(E.relative_to(R).as_posix()+'/')]
assert not any('/private/' in n or '/reference/' in n or '/reference-tls/' in n or n.endswith(('.key','.env')) for n in public)
artifact=load(E/'artifact.json');assert sha(R/artifact['path'])==artifact['sha256']
record={'result':'PASS','receiptHashesChecked':count,'historicalCanonicalFilesUnchanged':len(reuse['historicalCanonicalFiles']),'rawArchiveEntries':len(raw['entries']),'sourceSnapshotFiles':len(snapshot['files']),'samples':sum(n.startswith('packaging/sample-data/') for n in snapshot['files']),'lifecycleReceipt':unit['status'],'nextExecutable':next_unit,'releaseLanguages':len(langs),'sourceAndArtifactStable':True,'ownedProcessesStopped':True,'privateFixturesExcluded':True,'whitespaceCheck':True,'statusDocumentHashes':{n:sha(R/n) for n in ['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','docs/PRODUCT_COMPLETION_PLAN.md']},'wholeProductComplete':False,'packageInstallDeploymentByThisWorkUnit':False}
(E/'final-audit.json').write_text(json.dumps(record,indent=2)+'\n',encoding='utf-8');print(json.dumps(record))
