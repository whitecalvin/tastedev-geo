from pathlib import Path
import json,os,subprocess,sys,time
E=Path(__file__).resolve().parent;record=E/'unicode-identifiers-pipeline.json';assert not record.exists(), 'Resume the recorded failed gate instead of starting twice'
state={'status':'RUNNING','started':time.time(),'gates':[],'operatingDataTouched':False,'wholeProductComplete':False}
def save():record.write_text(json.dumps(state,indent=2)+'\n')
for mode in ['unicode-identifiers-debug','unicode-identifiers-release','identity-live-unicode-debug','identity-live-unicode-release','release-build']:
 state['activeGate']=mode;save()
 result=subprocess.run([sys.executable,'-B',str(E/'run-change-gate.py'),mode],env=os.environ)
 state['gates'].append({'mode':mode,'exit':result.returncode})
 if result.returncode:
  state.update(status='FAILED',failedGate=mode);save();sys.exit(result.returncode)
 state['lastSuccessfulGate']=mode;save()
state.update(status='SOURCE_GATES_PASS_NEW_NATIVE_ACCEPTANCE_PENDING',activeGate=None);save();print(json.dumps(state),flush=True)
