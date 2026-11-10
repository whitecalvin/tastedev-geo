from pathlib import Path
import hashlib,json,subprocess,sys
E=Path(__file__).resolve().parent
q=json.loads((E/'gml-axis-debug-qualified.json').read_text())
assert q['status']=='PASS_WITH_FAILED_TARGET_RESUMED'
assert all(hashlib.sha256(Path(p).read_bytes()).hexdigest()==h for p,h in q['inputs'].items())
assert all(hashlib.sha256((E/p).read_bytes()).hexdigest()==h for p,h in q['evidence'].items())
records=[{'gate':'gml-axis-debug-qualified.json','exit':0}]
for mode in ['gml-axis-release','gml-axis-clippy','release-build']:
 result=subprocess.run([sys.executable,'-B',str(E/'run-change-gate.py'),mode])
 records.append({'gate':mode,'exit':result.returncode})
 (E/'gml-axis-pipeline.json').write_text(json.dumps({'status':'RUNNING' if result.returncode==0 else 'FAILED','gates':records},indent=2)+'\n')
 if result.returncode:sys.exit(result.returncode)
(E/'gml-axis-pipeline.json').write_text(json.dumps({'status':'PASS','gates':records},indent=2)+'\n')
