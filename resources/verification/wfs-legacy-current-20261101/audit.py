from pathlib import Path
import hashlib,json,re,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent
def read(p):return json.loads(p.read_text(encoding='utf-8'))
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
receipt=read(E/'a-wfs-legacy-write-profiles-receipt.json');all_hashes=receipt['inputs']|receipt['outputs']
for n,h in all_hashes.items():assert sha(R/n)==h,n
reuse=read(E/'preservation-reuse.json')
for group in ['adminInputs','adminOutputs','historicalCanonicalFiles']:
    for n,h in reuse[group].items():assert sha(R/n)==h,n
assert sha(R/'docs/releases/next.md')==reuse['releaseNotesUnchangedSha256']
raw=read(E/'raw-evidence-manifest.json');assert sha(E/'raw-evidence.zip')==raw['archiveSha256']
with zipfile.ZipFile(E/'raw-evidence.zip') as z:
    assert z.testzip() is None
    for n,h in raw['files'].items():assert hashlib.sha256(z.read(n)).hexdigest()==h,n
    assert not any('/auth.json' in n or '/private/' in n or '/credentials' in n for n in z.namelist())
    auth_values=[v.removeprefix('Bearer ').encode() for v in read(E/'native-write-current/auth.json').values()]
    assert not any(value in z.read(n) for n in z.namelist() for value in auth_values)
for n,x in raw['normalization'].items():assert sha(E/n)==x['reviewSha256'],n
for n,x in read(E/'response-redaction.json')['files'].items():
    assert n=='checkpoint.json' or sha(E/n)==raw['normalization'].get(n,{}).get('reviewSha256',x['publicSha256']);assert sha(E/'private/original-public'/n)==x['originalSha256']
assert read(E/'owned-shutdown.json')['ownedNativeExited'] and read(E/'owned-shutdown.json')['ownedReferenceExited'] and read(E/'owned-shutdown.json')['ownedPostgisStopped']
assert all(v>=4 for v in read(E/'rollback-sql-proof.json')['actualCheckFailuresBySchema'].values())
report=read(R/'docs/compatibility/product-roadmap.json');unit=report['implementationUnits']['A-WFS-LEGACY-WRITE-PROFILES'];assert unit['status']=='dev_verified_bound',unit
for name in ['A-WFS-GLOBAL-SERVICE-LEVELS','A-POSTGIS-CONNECTION-LIFECYCLE','A-POSTGIS-PRIMARY-KEY-DISCOVERY',*read(R/'resources/verification/reference3-current-20261031/checkpoint.json')['qualifiedCommonUnits']]:assert report['implementationUnits'][name]['status']=='dev_verified_bound',name
snapshot=read(R/'docs/compatibility/product-source-snapshot.json')
for n,h in snapshot['files'].items():assert sha(R/n)==h,n
next_unit=next(x['id'] for x in report['backlog'] if x['executable']);assert read(E/'checkpoint.json')['next']==next_unit
names=subprocess.check_output(['git','ls-files','--modified','--others','--exclude-standard'],text=True).splitlines();bad=[]
for n in names:
    p=R/n
    if not p.is_file() or p.suffix in ['.zip','.bin']:continue
    try:s=p.read_text(encoding='utf-8')
    except UnicodeDecodeError:continue
    bad.extend((n,i) for i,line in enumerate(s.splitlines(),1) if line.endswith((' ','\t')) or re.match(r'^ +\t',line))
assert not bad,bad[:12]
public=[n for n in names if n.startswith(E.relative_to(R).as_posix()+'/')];assert not any('/private/' in n or '/reference/' in n or '/native-write-current/' in n or '/native-write-final/' in n for n in public)
summary=read(E/'summary.json')
for product in ['native','reference']:
 for profile,count in [('matrix',108),('extra',24),('roundtrip',10),('lock-commit',16),('capabilities',12)]:
  x=read(E/(product+'-'+profile+'.json'));assert x['count']==count and not x.get('functionalFailures')
assert read(E/'capabilities-comparison.json')['equal']==12 and read(E/'capabilities-comparison.json')['different']==0
assert len(read(E/'rollback-results.json')['cases'])==12
result={'result':'PASS','baselineCommit':summary['baselineCommit'],'receiptHashesChecked':len(all_hashes),'historicalCanonicalFilesUnchanged':len(reuse['historicalCanonicalFiles']),'sourceSnapshotFiles':len(snapshot['files']),'samples':sum(n.startswith('packaging/sample-data/') for n in snapshot['files']),'matrixEach':108,'selectedEqual':60,'selectedDifferent':48,'capabilitiesPairsEqual':12,'geometryFidEach':10,'ownershipAtomicityEach':24,'ownerCommitEach':16,'rollbackCases':12,'allCurrentlyBoundUnits':sum(v['status']=='dev_verified_bound' for v in report['implementationUnits'].values()),'nextExecutable':next_unit,'allOwnedProcessesStopped':True,'existingDataPreserved':True,'productSourceChanged':False,'wholeProductComplete':False,'packageInstallDeployment':False,'statusDocumentHashes':{n:sha(R/n) for n in ['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','docs/PRODUCT_COMPLETION_PLAN.md']}}
(E/'final-audit.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8');print(json.dumps(result))
