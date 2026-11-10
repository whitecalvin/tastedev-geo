from pathlib import Path
import json,subprocess,sys
E=Path(__file__).resolve().parent
records=[]
for mode in ['gml-axis-filter-debug','gml-axis-filter-release','release-build']:
 result=subprocess.run([sys.executable,'-B',str(E/'run-change-gate.py'),mode])
 records.append({'gate':mode,'exit':result.returncode})
 (E/'gml-axis-resume-build.json').write_text(json.dumps({'status':'RUNNING' if result.returncode==0 else 'FAILED','gates':records},indent=2)+'\n')
 if result.returncode:sys.exit(result.returncode)
(E/'gml-axis-resume-build.json').write_text(json.dumps({'status':'PASS','gates':records},indent=2)+'\n')
