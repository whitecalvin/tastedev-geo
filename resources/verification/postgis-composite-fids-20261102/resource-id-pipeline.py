from pathlib import Path
import json, subprocess, sys, time
E=Path(__file__).resolve().parent
gates=['identity-live-resource-id-debug','identity-live-resource-id-release','resource-id-clippy','release-build']
records=[]
for mode in gates:
    result=subprocess.run([sys.executable,'-B',str(E/'run-change-gate.py'),mode])
    records.append({'gate':mode,'exit':result.returncode})
    (E/'resource-id-pipeline.json').write_text(json.dumps({'status':'RUNNING' if result.returncode==0 else 'FAILED','gates':records},indent=2)+'\n',encoding='utf-8')
    if result.returncode: sys.exit(result.returncode)
(E/'resource-id-pipeline.json').write_text(json.dumps({'status':'PASS','gates':records},indent=2)+'\n',encoding='utf-8')
