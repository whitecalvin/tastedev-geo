from pathlib import Path
import hashlib,json,os,shutil,subprocess
R=Path.cwd();E=Path(__file__).resolve().parent
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
assert json.loads((E/'owned-shutdown.json').read_text())['allOwnedProcessesStopped']
free_before=shutil.disk_usage(E).free;removed=[];preserved=[]
for profile in (E/'private').iterdir():
 if not profile.is_dir() or not (profile/'data').is_dir():continue
 originals={}
 for p in (profile/'data').rglob('*'):
  if p.is_file() and not p.is_symlink():originals.setdefault((p.name,p.stat().st_size),[]).append(p)
 for temp in (profile/'tmp').glob('tastegeo-vector-*'):
  assert temp.resolve().is_relative_to((E/'private').resolve()) and not temp.is_symlink()
  files=[p for p in temp.rglob('*') if p.is_file()];matches=[]
  for p in files:
   assert p.resolve().is_relative_to(temp.resolve()) and not p.is_symlink()
   digest=sha(p);copies=[x for x in originals.get((p.name,p.stat().st_size),[]) if sha(x)==digest]
   if not copies:break
   matches.append((p,copies[0],digest,p.stat().st_size))
  if len(matches)!=len(files):preserved.append(str(temp.relative_to(R)));continue
  tracked=subprocess.check_output(['git','ls-files','--',str(temp.relative_to(R))],text=True)
  assert not tracked
  for p,original,digest,size in matches:
   assert sha(original)==digest and sha(p)==digest
   p.unlink();removed.append({'deleted':p.relative_to(R).as_posix(),'preserved':original.relative_to(R).as_posix(),'sha256':digest,'bytes':size})
  for p in sorted(temp.rglob('*'),key=lambda p:len(p.parts),reverse=True):
   if p.is_dir():p.rmdir()
  temp.rmdir()
for row in removed:assert sha(R/row['preserved'])==row['sha256']
result={'scope':'Stopped owned per-profile TMP tastegeo-vector snapshots only; no target/cache/source/auth/state/recovery/evidence deletion.','allOwnedProcessesStopped':True,'freeBefore':free_before,'freeAfter':shutil.disk_usage(E).free,'logicalBytesRemoved':sum(x['bytes'] for x in removed),'removedFiles':removed,'unknownSnapshotsPreserved':preserved}
(E/'owned-temp-cleanup.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
print(json.dumps({'removedFiles':len(removed),'logicalBytes':result['logicalBytesRemoved'],'unknownPreserved':len(preserved)}))
