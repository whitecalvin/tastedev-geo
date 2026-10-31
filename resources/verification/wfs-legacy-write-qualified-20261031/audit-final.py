from pathlib import Path
import json,hashlib,ast,subprocess
R=Path.cwd();E=Path(__file__).resolve().parent;Q=R/'resources/verification/wfs-legacy-write-qualified-20261031';OLD=R/'resources/verification/wfs-global-levels-qualified-20261031'
def read(p):return json.loads(p.read_text('utf-8'))
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def write(p,d):p.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
bound={};receipts=list(Q.glob('*-receipt.json'));assert len(receipts)==14
for p in receipts:
 d=read(p)
 for kind in ['inputs','outputs']:
  for n,h in d[kind].items():assert n not in bound or bound[n]==h,n;bound[n]=h
for n,h in bound.items():assert (R/n).is_file() and sha(R/n)==h,n
b=read(Q/'candidate-binding.json');assert read(R/'docs/compatibility/product-source-snapshot.json')['files']==b['inputs']
report=read(R/'docs/compatibility/product-roadmap.json');assert not report['overallComplete'];assert report['backlog'][0]['id']=='A-WFS-ROUTED-WRITE-PROFILES';assert report['candidate']['files']==1112 and report['candidate']['samples']==242
assert report['inputs']['docs/compatibility/feature-inventory.csv']==sha(R/'docs/compatibility/feature-inventory.csv')
for review in read(R/'docs/compatibility/product-scope.json')['assessments']:assert sha(R/review['path'])==review['sha256']
units=report['implementationUnits'];legacy=next(v for v in units if v['id']=='A-WFS-LEGACY-WRITE-PROFILES') if isinstance(units,list) else units['A-WFS-LEGACY-WRITE-PROFILES'];assert legacy['status']=='dev_verified_bound'
history={};pending=[E/'preservation-before.json'];seen=set()
while pending:
 p=pending.pop()
 if p in seen:continue
 seen.add(p)
 for n,h in read(p).items():
  assert n not in history or history[n]==h,n;history[n]=h
  if Path(n).name=='preservation-before.json':pending.append(R/n)
for n,h in read(OLD/'a-wfs-global-service-levels-receipt.json')['outputs'].items():assert n not in history or history[n]==h,n;history[n]=h
historicalSourceDelta=[]
for n,h in history.items():
 if n.startswith(('resources/','artifacts/','apps/admin/.runtime/','target/')):assert sha(R/n)==h,n
 elif sha(R/n)!=h:historicalSourceDelta.append(n)
# Historical source snapshots are not immutable current source. Current source is separately bound above.
currentStart=read(E/'preservation-before.json');assert all(sha(R/n)==h for n,h in currentStart.items())
archive=read(E/'admin-intermediate-preserved.json');dst=R/archive['destination'];assert all(sha(dst/n)==h for n,h in archive['files'].items())
assert sha(R/'artifacts/build/wfs-legacy-write-20261031/tastegeo-server.exe')==read(E/'native-intermediate-live.json')['exeSha256']
node=R/'resources/verification/node-security-20261029/node.exe'
for p in Q.iterdir():
 if p.suffix=='.json':read(p)
 if p.suffix=='.py':ast.parse(p.read_text('utf-8'),filename=str(p))
 if p.suffix=='.mjs':subprocess.run([str(node),'--check',str(p)],check=True,capture_output=True)
 if p.suffix in {'.json','.py','.mjs','.md','.log','.sql'}:
  assert all(line==line.rstrip(' \t') for line in p.read_text('utf-8').splitlines()),p.name
for p in [R/'crates/tastegeo-wfs/src/legacy_write.rs',R/'crates/tastegeo-server/src/wfs_legacy.rs',R/'resources/guides/wfs-legacy-write-20261031/README.ko.md']:assert all(s==s.rstrip(' \t') for s in p.read_text('utf-8').splitlines())
assert not (E/'whitespace-cached.log').read_text('utf-8').strip()
assert not any('trailing whitespace' in line or 'blank line at EOF' in line for line in (E/'whitespace-final.log').read_text('utf-8').splitlines())
d={'status':'FINAL_BOUND_FILE_HASH_AUDIT_PASS','receipts':len(receipts),'uniqueCurrentBoundFiles':len(bound),'currentSourceInputs':len(b['inputs']),'historicalEvidenceAndArtifactsPreserved':sum(n.startswith(('resources/','artifacts/','apps/admin/.runtime/','target/')) for n in history),'historicalLiveSourceSnapshotDelta':historicalSourceDelta,'currentStartCanonicalFilesPreserved':len(currentStart),'historicalPreservationManifests':len(seen),'intermediateAdminFilesPreserved':len(archive['files']),'samplesPreserved':242,'currentRoadmapFirst':'A-WFS-ROUTED-WRITE-PROFILES','overallComplete':False,'shutdown':read(E/'shutdown.json'),'notes':'CSV changed row LF fix updates only metadata output hashes; native/Admin artifacts unchanged. Audit/checkpoint and generated roadmap are final derived files, excluded from receipt self-hash cycles.'}
write(E/'final-audit.json',d);write(Q/'final-audit.json',d)
for n in ['roadmap-generation.log','roadmap-generation-resume.log','roadmap-generation-whitespace-final.log']:
 text=(E/n).read_text('utf-8');(Q/n).write_text('\n'.join(v.rstrip(' \t') for v in text.splitlines())+'\n',encoding='utf-8')
print(json.dumps(d))
