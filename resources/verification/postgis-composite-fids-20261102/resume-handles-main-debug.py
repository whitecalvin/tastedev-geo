from pathlib import Path
import hashlib,json,os,re,subprocess
E=Path(__file__).resolve().parent
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
g=json.loads((E/'core-profile-debug-other-targets-gate.json').read_text());assert g['exit']!=0 and not g['changedDuringGate']
for name,h in g['inputs'].items():assert sha(Path(name))==h,name
s=(E/'core-profile-debug-other-targets.log').read_text(encoding='utf-8')
m=re.search(r'Running unittests src\\main.rs \(([^\r\n]+\.exe)\)',s);assert m
binary=Path(m.group(1)).resolve();before=sha(binary)
main=s[m.end():]
completed=set(re.findall(r'^test (\S+) \.\.\. ok$',main,re.M))
listing=subprocess.check_output([str(binary),'--list'],text=True)
all_tests=set(re.findall(r'^(\S+): test$',listing,re.M));assert completed <= all_tests
pending=sorted(all_tests-completed);assert 'tests::readiness_probe_accepts_only_a_complete_success_status_line' in pending
out=E/'handles-debug-main-resume.json';assert not out.exists()
env={k:v for k,v in os.environ.items() if not k.startswith(('TASTEGEO','GEOSERVER','PG','POSTGIS'))}
env.update(RUST_TEST_THREADS='1',TEMP=str(E/'private/tmp'),TMP=str(E/'private/tmp'),TMPDIR=str(E/'private/tmp'))
log=E/'handles-debug-main-resume.log'
with log.open('wb') as f:r=subprocess.run([str(binary),*pending,'--exact','--test-threads=1'],env=env,stdout=f,stderr=subprocess.STDOUT)
assert sha(binary)==before
out.write_text(json.dumps({'exit':r.returncode,'binarySha256':before,'completedRetained':sorted(completed),'resumedOnly':pending,'logSha256':sha(log),'recompiled':False,'initialRecord':'core-profile-debug-other-targets-gate.json'},indent=2)+'\n')
print(json.dumps({'exit':r.returncode,'completedReused':len(completed),'resumed':pending}))
raise SystemExit(r.returncode)
