"""Continue after the failed SQL expectation; do not repeat green unit targets."""
from pathlib import Path
import hashlib, json, os, re, subprocess, time

R = Path.cwd()
E = Path(__file__).resolve().parent
sha = lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
names = subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard','--','crates','resources/vendor','Cargo.toml','Cargo.lock','rust-toolchain.toml'],text=True).splitlines()
inputs = {name:sha(R/name) for name in sorted(set(names)) if (R/name).is_file()}
env = {k:v for k,v in os.environ.items() if not k.startswith(('TASTEGEO','GEOSERVER','PG','POSTGIS'))}
env.update(CARGO_TARGET_DIR='target/release-gate',CARGO_BUILD_JOBS='1',RUST_TEST_THREADS='1',TEMP=str(E/'private/tmp'),TMP=str(E/'private/tmp'))
commands = [
    ('filter-new-decimal',['cargo','test','-p','tastegeo-filter','tests::decimal_xml_precision_and_cql_numeric_types_follow_frozen_reference','--','--exact']),
    ('postgis-integration',['cargo','test','-p','tastegeo-store-postgis','--test','*']),
    ('wfs-decimal-debug',['cargo','test','-p','tastegeo-wfs']),
    ('remaining-doc-tests',['cargo','test','--doc','-p','tastegeo-datastore-api','-p','tastegeo-filter','-p','tastegeo-store-postgis']),
]
records=[]
for name,command in commands:
    log=E/(name+'.log'); receipt=E/(name+'-gate.json')
    if receipt.exists():
        old=json.loads(receipt.read_text())
        if old['exit']==0 and old['inputs']==inputs and log.is_file() and old['logSha256']==sha(log):
            records.append(old); print(name+' unchanged successful gate reused',flush=True); continue
    if log.exists():
        attempt=name+'-attempt-'+str(time.time_ns())
        log.rename(E/(attempt+'.log'))
        if receipt.exists():receipt.rename(E/(attempt+'-gate.json'))
    start=time.monotonic()
    with log.open('wb') as output:
        result=subprocess.run(command,env=env,stdout=output,stderr=subprocess.STDOUT)
    changed=[n for n,h in inputs.items() if sha(R/n)!=h]
    record={'name':name,'command':command,'exit':result.returncode,'seconds':round(time.monotonic()-start,2),'inputs':inputs,'changedDuringGate':changed,'logSha256':sha(log)}
    matches=re.findall(r'test result: ok\. (\d+) passed; \d+ failed; (\d+) ignored',log.read_text(encoding='utf-8'))
    record.update(passed=sum(int(m[0]) for m in matches),ignored=sum(int(m[1]) for m in matches))
    receipt.write_text(json.dumps(record,indent=2)+'\n',encoding='utf-8',newline='\n')
    records.append(record)
    print(json.dumps({k:v for k,v in record.items() if k!='inputs'}),flush=True)
    if result.returncode or changed:raise SystemExit(result.returncode or 1)
(E/'decimal-debug-resume.json').write_text(json.dumps({'gates':[{'name':r['name'],'exit':r['exit'],'passed':r['passed'],'ignored':r['ignored'],'receipt':r['name']+'-gate.json'} for r in records],'initialUnitResults':'API25, filter28, PostGIS26 plus one corrected SQL-contract retry; source and scope boundaries in PROGRESS.ko.md','productionEnvironmentRemoved':True},indent=2)+'\n',encoding='utf-8',newline='\n')
