from pathlib import Path
import json,os,subprocess,sys,time
E=Path(__file__).resolve().parent;record=E/'legacy-feature-id-pipeline.json';assert not record.exists(), 'Resume the recorded failed gate'
state={'status':'RUNNING','started':time.time(),'gates':[],'operatingDataTouched':False,'wholeProductComplete':False}
def save():record.write_text(json.dumps(state,indent=2)+'\n')
for mode in ['legacy-feature-id-debug','legacy-feature-id-release','release-build']:
 state['activeGate']=mode;save();result=subprocess.run([sys.executable,'-B',str(E/'run-change-gate.py'),mode],env=os.environ);state['gates'].append({'mode':mode,'exit':result.returncode})
 if result.returncode:state.update(status='FAILED',failedGate=mode);save();sys.exit(result.returncode)
 state['lastSuccessfulGate']=mode;save()
state.update(status='SOURCE_GATES_PASS_FAILED_WRITE_REPLAY_PENDING',activeGate=None);save();print(json.dumps(state),flush=True)
