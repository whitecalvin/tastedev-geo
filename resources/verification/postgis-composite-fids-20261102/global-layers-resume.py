from pathlib import Path
import json,os,subprocess,sys,time
E=Path(__file__).resolve().parent
old=json.loads((E/'global-layers-pipeline.json').read_text())
assert old['status']=='FAILED' and old['failedGate']=='global-layers-debug', 'Confirm the original pipeline is terminal at its invalidated gate'
record=E/'global-layers-resume.json'
assert not record.exists(), 'Resume the recorded failed gate rather than starting twice'
state={'status':'RUNNING','reason':'Extensionless global mutation contract added; previous Debug inputs changed before later gates. Clippy also invalidated.','started':time.time(),'gates':[],'operatingDataTouched':False,'wholeProductComplete':False}
def save():record.write_text(json.dumps(state,indent=2)+'\n')
for mode in ['global-layers-clippy','global-layers-debug','global-layers-release','global-layers-preconditions-release','release-build']:
 state['activeGate']=mode;save()
 result=subprocess.run([sys.executable,'-B',str(E/'run-change-gate.py'),mode],env=os.environ)
 state['gates'].append({'mode':mode,'exit':result.returncode})
 if result.returncode:
  state.update(status='FAILED',failedGate=mode);save();sys.exit(result.returncode)
 state['lastSuccessfulGate']=mode;save()
state.update(status='SOURCE_GATES_PASS_LIVE_ACCEPTANCE_PENDING',activeGate=None);save()
print(json.dumps(state),flush=True)
