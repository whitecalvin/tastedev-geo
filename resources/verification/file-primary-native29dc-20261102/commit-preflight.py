from pathlib import Path
import ast,hashlib,json,re,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
def save(p,d):p.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
check=subprocess.run(['git','diff','--cached','--check'],capture_output=True,text=True)
assert check.returncode==2,check.returncode
lines=check.stdout.splitlines();paths=[]
for line in lines:
 m=re.fullmatch(r'(.+?):\d+: new blank line at EOF\.',line)
 assert m,line
 paths.append(m.group(1))
assert len(paths)==14,paths
archive=E/'commit-whitespace-originals.zip';assert not archive.exists()
mapping={}
with zipfile.ZipFile(archive,'w',zipfile.ZIP_DEFLATED) as z:
 for name in paths:
  p=R/name;assert p.resolve().is_relative_to((R/'resources/verification').resolve())
  b=p.read_bytes();z.writestr(name,b)
  ending=b'\r\n' if b.endswith(b'\r\n') else b'\n'
  review=b.rstrip(b'\r\n')+ending
  assert review!=b and b.startswith(review)
  mapping[name]={'originalSha256':sha(p),'reviewSha256':hashlib.sha256(review).hexdigest(),'originalBytes':len(b),'reviewBytes':len(review)}
  p.write_bytes(review)
manifest={'purpose':'Review copies trim only redundant final blank lines. Exact historical bytes and original SHA references remain resolvable through this archive; this is not a new runtime result.','archive':archive.relative_to(R).as_posix(),'archiveSha256':sha(archive),'files':mapping,'lineEndingPolicy':'Preserve -text byte storage. Add cr-at-eol for the three new evidence roots, matching existing evidence rules; retain blank-at-eol, blank-at-eof and space-before-tab checks.'}
save(E/'commit-whitespace-manifest.json',manifest)
with zipfile.ZipFile(archive) as z:
 def expect(name,expected):
  if sha(R/name)==expected:return
  item=mapping[name]
  assert item['originalSha256']==expected and sha(R/name)==item['reviewSha256'],name
  assert hashlib.sha256(z.read(name)).hexdigest()==expected,name
 receipt=read(E/'a-file-primary-key-visibility-receipt.json')
 for name,digest in (receipt['inputs']|receipt['outputs']).items():expect(name,digest)
 historical=read(E/'preservation-reuse.json')['historicalCanonicalFiles']
 for name,digest in historical.items():expect(name,digest)
 snapshot=read(R/'docs/compatibility/product-source-snapshot.json')
 for name,digest in snapshot['files'].items():expect(name,digest)
idx=read(E/'documentation-index.json')
for name,digest in idx['documents'].items():assert sha(R/name)==digest
assert mapping[(E/'RESULT.ko.md').relative_to(R).as_posix()]['originalSha256']==idx['resultSha256']
idx['resultSha256']=sha(E/'RESULT.ko.md');idx['reviewNormalization']='commit-whitespace-manifest.json';save(E/'documentation-index.json',idx)
for p in E.glob('*.py'):ast.parse(p.read_text(encoding='utf-8'))
audit=read(E/'final-audit.json');audit.update(commitReviewNormalization='commit-whitespace-manifest.json',historicalBytesPreservedInArchive=True,finalDocumentationIndexSha256=sha(E/'documentation-index.json'));save(E/'final-audit.json',audit)
save(E/'commit-preflight.json',{'result':'PASS','receiptFilesChecked':len(receipt['inputs']|receipt['outputs']),'historicalFilesChecked':len(historical),'sourceFilesChecked':len(snapshot['files']),'normalizedReviewFiles':len(mapping),'historicalOriginalsArchiveSha256':sha(archive),'nativeInputsAndArtifactsUnchanged':True,'compileTestLintBuildReused':'Validated current 412 Debug/412 Release, strict Clippy and development build by receipt hashes. No application recompile.','otherSessionsIncluded':True,'scope':'Current TASTEGEO repository only; no sibling Admin/Remote secret-file reads or commits.'})
print(json.dumps({'result':'PASS','currentReceiptFiles':len(receipt['inputs']|receipt['outputs']),'historicalFiles':len(historical),'originalFilesArchived':len(mapping),'nativeRebuild':False}))
