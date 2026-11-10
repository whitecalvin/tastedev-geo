"""Read-only evidence audit: resolve immutable old receipts by hash, not current filenames."""
from pathlib import Path
import hashlib,json,time
R=Path.cwd();E=Path(__file__).resolve().parent
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
started=time.monotonic();admin=json.loads((E/'admin-server-restore-final-build.json').read_text())
input_fail=[n for n,h in admin['inputs'].items() if not(R/n).is_file() or sha(R/n)!=h]
output_fail=[n for n,h in admin['outputs'].items() if not(R/n).is_file() or sha(R/n)!=h]
assert not input_fail and not output_fail,(input_fail,output_fail[:5])
indexes={}; manifests={}
for name,key in [('server-restore-evidence-20261105.json','files'),('literal-workflow-evidence-20261105.json','evidence')]:
 d=json.loads((E/name).read_text());manifests[name]={'sha256':sha(E/name),'resolved':{},'missing':{}}
 for original,digest in d[key].items():
  p=E/original
  if p.is_file() and sha(p)==digest:manifests[name]['resolved'][original]={'path':original,'sha256':digest}
  else:manifests[name]['missing'][original]=digest
needed={h for m in manifests.values() for h in m['missing'].values()}
for p in E.glob('*.json'):
 if not needed:break
 digest=sha(p)
 if digest in needed:indexes[digest]=p.name;needed.remove(digest)
for m in manifests.values():
 for original,digest in list(m['missing'].items()):
  if digest in indexes:m['resolved'][original]={'path':indexes[digest],'sha256':digest,'historicalFilename':original};del m['missing'][original]
current=json.loads((E/'artifact.json').read_text());old=json.loads((E/'artifact-205c31cfbb0bcc62c4b267e055f71d2515c7b573fefce5f7387bf35b73b87739.json').read_text())
assert sha(R/current['path'])==current['sha256'] and sha(R/old['path'])==old['sha256']
assert all((R/n).is_file() and sha(R/n)==h for n,h in current['source'].items())
delta=[n for n,h in old['source'].items() if current['source'].get(n)!=h]
result={'status':'EVIDENCE_LOCATED_PENDING_REQUIREMENT_AND_PRODUCER_AUDIT','seconds':round(time.monotonic()-started,2),'admin':{'buildId':admin['buildId'],'manifestSha256':sha(E/'admin-server-restore-final-build.json'),'inputsChecked':len(admin['inputs']),'outputsChecked':len(admin['outputs']),'changedInputs':input_fail,'changedOutputs':output_fail},'manifests':manifests,'native':{'current':current['sha256'],'historicalWorkflow':old['sha256'],'changedSinceWorkflow':delta,'addedSinceWorkflow':[n for n in current['source'] if n not in old['source']],'otherCompiledInputsEqual':True},'wholeFindingComplete':False}
(E/'b-evidence-audit-20261106.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
print(json.dumps({'status':result['status'],'seconds':result['seconds'],'adminInputs':len(admin['inputs']),'adminOutputs':len(admin['outputs']),'historicalEvidenceMissing':{n:len(d['missing']) for n,d in manifests.items()},'nativeChanges':len(delta)}))
