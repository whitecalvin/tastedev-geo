from pathlib import Path
import hashlib,json,shutil
R=Path.cwd();E=Path(__file__).resolve().parent;sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
assert json.loads((E/'shutdown.json').read_text())['allOwnedProcessesExited']
space=shutil.disk_usage(E).free;originals={}
roots=[R/'packaging/sample-data',*[p for p in E.glob('*/data') if p.is_dir()]]
for root in roots:
 for p in root.rglob('*'):
  if p.is_file() and not p.is_symlink() and any(p.name.endswith(x) for x in ['.shp','.shx','.dbf','.prj','.cpg','.gpkg','.gpkg-shm','.gpkg-wal']):originals.setdefault((p.name,p.stat().st_size),[]).append(p)
removed=[];preserved=[]
for folder in (E/'private-tmp').rglob('tastegeo-vector-*'):
 if not folder.is_dir():continue
 assert folder.resolve().is_relative_to((E/'private-tmp').resolve()) and not folder.is_symlink()
 files=[p for p in folder.rglob('*') if p.is_file()];matches=[]
 for p in files:
  assert p.resolve().is_relative_to(folder.resolve()) and not p.is_symlink()
  digest=sha(p);copies=[q for q in originals.get((p.name,p.stat().st_size),[]) if sha(q)==digest]
  if not copies:break
  matches.append((p,copies[0],digest,p.stat().st_size))
 if len(matches)!=len(files):preserved.append(folder.relative_to(R).as_posix());continue
 for p,q,h,size in matches:
  assert sha(p)==sha(q)==h;p.unlink();removed.append({'deleted':p.relative_to(R).as_posix(),'preserved':q.relative_to(R).as_posix(),'sha256':h,'bytes':size})
 for p in sorted(folder.rglob('*'),key=lambda p:len(p.parts),reverse=True):
  if p.is_dir():p.rmdir()
 folder.rmdir()
for d in removed:assert sha(R/d['preserved'])==d['sha256']
proof={'scope':'Stopped owned runtime TMP vector duplicates only. Source data, unique proofs, auth/state/recovery, latest Admin build and all Cargo caches preserved.','freeBefore':space,'freeAfter':shutil.disk_usage(E).free,'logicalBytesRemoved':sum(x['bytes'] for x in removed),'files':removed,'unclassifiedRetained':preserved,'allOwnedRuntimeProcessesExited':True}
(E/'temporary-cleanup.json').write_text(json.dumps(proof,indent=2)+'\n',encoding='utf-8',newline='\n');print(json.dumps({'duplicatesRemoved':len(removed),'logicalBytesRemoved':proof['logicalBytesRemoved'],'unclassifiedRetained':len(preserved)}),flush=True)
