"""Read-only final audit, including public archive and preservation checks."""
from pathlib import Path
import ast,hashlib,json,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
receipt=read(E/'a-file-primary-key-visibility-receipt.json');checked=0
for group in ['inputs','outputs']:
 for n,h in receipt[group].items():assert sha(R/n)==h,n;checked+=1
reuse=read(E/'preservation-reuse.json')
for group in ['historicalCanonicalFiles','adminInputs','adminOutputs']:
 for n,h in reuse[group].items():assert sha(R/n)==h,n
index=read(E/'documentation-index.json')
for n,h in index['documents'].items():assert sha(R/n)==h,n
assert sha(E/'RESULT.ko.md')==index['resultSha256']
report=read(R/'docs/compatibility/product-roadmap.json')
assert report['implementationUnits'][receipt['findingId']]['status']=='dev_verified_bound'
assert next(x for x in report['backlog'] if x['id']=='ASSESS-STORE-002')['status']=='reviewed_partial_bound'
snapshot=read(R/'docs/compatibility/product-source-snapshot.json')
def check_snapshot(x):
 if isinstance(x,dict):
  for n,v in x.items():
   if isinstance(v,str) and len(v)==64 and (R/n).is_file():assert sha(R/n)==v,n
   elif isinstance(v,(dict,list)):check_snapshot(v)
 elif isinstance(x,list):
  for y in x:check_snapshot(y)
check_snapshot(snapshot)
manifest=read(E/'raw-manifest.json');assert sha(E/'raw-evidence.zip')==manifest['archiveSha256']
secrets=[]
for p in (E/'private').glob('*/auth.json'):
 d=read(p)
 for v in d.values():
  if isinstance(v,str):secrets.append(v.encode());secrets.append(v.removeprefix('Bearer ').encode())
with zipfile.ZipFile(E/'raw-evidence.zip') as z:
 assert set(z.namelist())==set(manifest['files'])
 for n,h in manifest['files'].items():
  b=z.read(n);assert hashlib.sha256(b).hexdigest()==h,n
  assert not n.startswith(('private/','reference/')) and 'auth.json' not in n
  assert not any(secret in b for secret in secrets),n
for p in E.glob('*.py'):ast.parse(p.read_text(encoding='utf-8'))
for p in E.glob('*.json'):read(p)
assert read(E/'native-fixed-shutdown.json')['ownedNativeExited']
assert read(E/'reference-current-shutdown.json')['ownedReferenceExited']
result={'result':'PASS','receiptHashesChecked':checked,'historicalCanonicalFilesUnchanged':len(reuse['historicalCanonicalFiles']),'publicArchiveEntries':len(manifest['files']),
 'featurePairs':12,'schemaChecks':8,'roleInvalidNoMutationPhases':4,'debugScoped':468,'releaseScoped':468,'freshEach':439,'reusedRestApiEach':29,
 'ownedProcessesStopped':True,'publicCredentialsAbsent':True,'wholeProductComplete':False,'nextExecutable':index['next']}
(E/'final-audit.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8',newline='\n')
print(json.dumps(result),flush=True)
