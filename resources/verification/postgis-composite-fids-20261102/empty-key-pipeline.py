from pathlib import Path
import json,subprocess,sys
E=Path(__file__).resolve().parent
records=[]
for mode in ['empty-key-postgis-debug','empty-key-postgis-release','identity-live-debug','identity-live-release','empty-key-clippy','release-build']:
 result=subprocess.run([sys.executable,'-B',str(E/'run-change-gate.py'),mode])
 records.append({'gate':mode,'exit':result.returncode})
 (E/'empty-key-pipeline.json').write_text(json.dumps({'status':'RUNNING' if result.returncode==0 else 'FAILED','gates':records},indent=2)+'\n')
 if result.returncode:sys.exit(result.returncode)
(E/'empty-key-pipeline.json').write_text(json.dumps({'status':'PASS','gates':records},indent=2)+'\n')
