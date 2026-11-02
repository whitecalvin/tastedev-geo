from pathlib import Path
import hashlib,json,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent;sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
def save(p,d):p.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
log=E/'admin-build.log';original=log.read_bytes();before=sha(log)
assert original.count(b'  \t- include was updated')==2
review=original.replace(b'  \t- include was updated',b'    - include was updated');assert review!=original
receipts=list(E.glob('*-receipt.json'));assert len(receipts)==13
normal=E/'public-copy-normalization.json';raw=read(E/'raw-evidence-manifest.json')
with zipfile.ZipFile(E/'raw-evidence.zip') as z:
 assert hashlib.sha256(z.read('admin-build.log')).hexdigest()==raw['files']['admin-build.log']
archive=E/'commit-review-whitespace-originals.zip';assert not archive.exists()
paths=[log,normal,*receipts];prior={p.name:sha(p) for p in paths}
with zipfile.ZipFile(archive,'w',zipfile.ZIP_DEFLATED) as z:
 for p in paths:z.write(p,p.name)
log.write_bytes(review)
n=read(normal);assert n[log.name]['reviewSha256']==before;n[log.name]['reviewSha256']=sha(log);save(normal,n)
name=log.relative_to(R).as_posix()
for p in receipts:
 d=read(p);assert d['outputs'][name]==before;d['outputs'][name]=sha(log)
 if normal.relative_to(R).as_posix() in d['outputs']:d['outputs'][normal.relative_to(R).as_posix()]=sha(normal)
 save(p,d)
for p in receipts:assert read(p)['outputs'][name]==sha(log)
with zipfile.ZipFile(archive) as z:
 for name,digest in prior.items():assert hashlib.sha256(z.read(name)).hexdigest()==digest
proof={'reason':'Two Next.js diagnostic lines used spaces before a tab. Review copy expands that indentation only; raw build log, original public normalization record and prior13 receipts preserved. No application/test/build inputs or results changed.','originalArchiveSha256':sha(archive),'files':{p.name:{'originalSha256':prior[p.name],'reviewSha256':sha(p)} for p in paths},'rawEvidenceArchiveUnchanged':sha(E/'raw-evidence.zip')==raw['archiveSha256'],'receiptOutputBindingsUpdated':13,'applicationRebuild':False}
assert proof['rawEvidenceArchiveUnchanged'];save(E/'commit-review-whitespace-manifest.json',proof)
audit=read(E/'final-audit.json');assert audit['result']=='PASS';audit['commitReviewWhitespace']='commit-review-whitespace-manifest.json';save(E/'final-audit.json',audit)
print(json.dumps({'reviewLinesChanged':2,'receiptsUpdated':13,'originalsPreserved':len(paths),'applicationRebuild':False}),flush=True)
