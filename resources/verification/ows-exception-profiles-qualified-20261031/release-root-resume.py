from pathlib import Path
import json,subprocess,os,time
E=Path('resources/verification/ows-exception-profiles-20261031');deadline=time.monotonic()+1800
while not (E/'release-gates.json').exists() or not (E/'final-artifact.json').exists() or '/root-candidate/' not in json.loads((E/'final-artifact.json').read_text())['path']:
 assert time.monotonic()<deadline;time.sleep(1)
assert all(g['exit']==0 for g in json.loads((E/'release-gates.json').read_text()));env=dict(os.environ,CARGO_TARGET_DIR='target/release-gate',CARGO_BUILD_JOBS='2');out=[]
for name,log in [('xml_dispatch','release-xml-reader-resume.log'),('capabilities_negotiation','release-capabilities-root-resume.log')]:
 with (E/log).open('wb') as f:p=subprocess.run(['cargo','test','--release','-p','tastegeo-server','--lib',name],env=env,stdout=f,stderr=subprocess.STDOUT)
 out.append({'name':name,'exit':p.returncode,'currentArtifact':json.loads((E/'final-artifact.json').read_text())['sha256']});assert p.returncode==0,name
(E/'release-root-resume.json').write_text(json.dumps(out,indent=2)+'\n');print('Final XML/root Release input revalidation PASS')
