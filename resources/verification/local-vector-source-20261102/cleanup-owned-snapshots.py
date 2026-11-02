"""Remove only proven duplicate snapshots in this stopped test process's private TMP."""
from pathlib import Path
import hashlib,json,shutil
R=Path.cwd().resolve();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'));sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
assert read(E/'after-shutdown.json')['ownedNativeExited']
root=(E/'private/after/tmp').resolve();assert root.is_relative_to((E/'private').resolve()) and root.is_relative_to(R)
known={}
for base in [R/'packaging/sample-data/data',E/'private/after/data/data',E/'reference/data/data']:
 for p in base.rglob('*'):
  if p.is_file() and p.suffix.lower() in ['.gpkg','.shp','.shx','.dbf','.prj','.cpg']:
   known.setdefault(sha(p),str(p.relative_to(R)))
# The source of this deliberately temporary CPG is the literal used by after.py.
fixture=E/'utf8-cpg-fixture.bin'
if fixture.exists():assert fixture.read_bytes()==b'UTF-8'
else:fixture.write_bytes(b'UTF-8')
known[sha(fixture)]=str(fixture.relative_to(R))
before=shutil.disk_usage(R).free;deleted=[];retained=[];logical=0
for directory in list(root.iterdir()):
 if not directory.name.startswith('tastegeo-vector-') or not directory.is_dir() or directory.is_symlink() or directory.is_junction():
  retained.append({'path':str(directory.relative_to(R)),'reason':'Not an owned plain vector snapshot directory.'});continue
 target=directory.resolve();assert target.is_relative_to(root) and target!=root
 entries=list(directory.iterdir());proof=[]
 for p in entries:
  if not p.is_file() or p.is_symlink() or p.is_junction():break
  h=sha(p)
  if h not in known:break
  proof.append({'path':str(p.relative_to(R)),'sha256':h,'preservedSource':known[h],'bytes':p.stat().st_size})
 if len(proof)!=len(entries):
  retained.append({'path':str(directory.relative_to(R)),'reason':'Unique/unclassified bytes or non-regular entry; preserved.'});continue
 try:
  shutil.rmtree(target);logical+=sum(p['bytes'] for p in proof);deleted.append({'directory':str(directory.relative_to(R)),'files':proof})
 except OSError as error:retained.append({'path':str(directory.relative_to(R)),'reason':'Cleanup failed; source proof retained.','errno':error.errno,'verifiedDuplicateFiles':proof})
result={'scope':'Only private TMP created for the now-exited owned Native. Original data, failed fixtures, Cargo targets, binaries and public evidence are preserved. This is verifier cleanup, not product crash-orphan reclamation.',
 'freeBytesBefore':before,'freeBytesAfter':shutil.disk_usage(R).free,'logicalDuplicateBytesRemoved':logical,'deleted':deleted,'retained':retained}
(E/'snapshot-cleanup.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8',newline='\n');print(json.dumps({'duplicateDirectoriesRemoved':len(deleted),'logicalBytesRemoved':logical,'retained':len(retained)}),flush=True)
