"""Correct an empty test filter by reusing the exact current optimized unit-test executable."""
from pathlib import Path
import hashlib,json,os,re,shutil,subprocess,time
R=Path.cwd();E=Path(__file__).resolve().parent;sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
producer_path=E/'global-layers-release-gate.json';producer=json.loads(producer_path.read_text());assert producer['exit']==0 and not producer['changedDuringGate']
producer_log=E/'global-layers-release.log';assert sha(producer_log)==producer['logSha256']
for name,h in producer['inputs'].items():assert sha(R/name)==h,name
match=re.search(r'Running unittests .*?\(([^\r\n]+\.exe)\)',producer_log.read_text(encoding='utf-8'));assert match
binary=(R/match.group(1)).resolve();assert binary.parent==(R/'target/release-gate/release/deps').resolve() and binary.name.startswith('tastegeo_server-')
binary_sha=sha(binary);record_path=E/'global-layers-preconditions-release-gate.json';log=E/'global-layers-preconditions-release.log';old=json.loads(record_path.read_text());assert old['passed']==0 and old['exit']==0
for source,target in [(record_path,E/'global-layers-preconditions-release-zero-filter-20261106.json'),(log,E/'global-layers-preconditions-release-zero-filter-20261106.log')]:
 assert not target.exists();shutil.copy2(source,target)
env={k:v for k,v in os.environ.items() if not k.startswith(('TASTEGEO','GEOSERVER','PG','POSTGIS'))};env.update(RUST_TEST_THREADS='1',TEMP=str(E/'private/tmp'),TMP=str(E/'private/tmp'),TMPDIR=str(E/'private/tmp'))
command=[str(binary),'tests::catalog_draft_concurrency','--test-threads=1'];start=time.monotonic()
with log.open('wb') as stream:result=subprocess.run(command,env=env,stdout=stream,stderr=subprocess.STDOUT)
text=log.read_text(encoding='utf-8');matches=re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored',text);passed=sum(int(m[0]) for m in matches)
changed=[name for name,h in producer['inputs'].items() if sha(R/name)!=h]
record={'mode':'global-layers-preconditions-release','command':command,'exit':result.returncode,'seconds':round(time.monotonic()-start,2),'inputs':producer['inputs'],'changedDuringGate':changed,'logSha256':sha(log),'passed':passed,'ignored':sum(int(m[2]) for m in matches),'optimizedProducer':{'record':producer_path.name,'sha256':sha(producer_path),'binary':binary.relative_to(R).as_posix(),'binarySha256':binary_sha,'binaryUnchanged':sha(binary)==binary_sha},'correction':'Original filter used include filename rather than actual module and ran0 tests. Preserve that record and execute4 intended tests from the already compiled optimized binary; no recompilation.','environment':{'target':'target/release-gate/release/deps','testThreads':1,'productionEnvironmentRemoved':True,'ownedDatabase':False}}
record_path.write_text(json.dumps(record,indent=2)+'\n',encoding='utf-8')
assert result.returncode==0 and passed==4 and not changed and sha(binary)==binary_sha
print(json.dumps({k:v for k,v in record.items() if k not in ['inputs','command','environment']}))
