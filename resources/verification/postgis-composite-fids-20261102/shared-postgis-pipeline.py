"""Qualify actual same-connection multi-schema coordination, never relax EDIT_TARGET."""
from pathlib import Path
import json
import os
import subprocess
import sys
import time

E = Path(__file__).resolve().parent
path = E / 'shared-postgis-pipeline.json'
if path.exists():
    assert sys.argv[1:] == ['--resume'], 'Explicit failed-gate resume required'
    state = json.loads(path.read_text())
    assert state['status'] == 'FAILED', 'Observe active/terminal runner before resuming'
    state.setdefault('attempts', []).append({
        'status': state['status'], 'gates': state['gates'],
        'failedGate': state['failedGate'], 'observed': time.time()})
    resume_from = state['failedGate']
    retained = [item for item in state['gates'] if item['exit'] == 0]
    state.update(status='RUNNING', resumed=time.time(), gates=retained, failedGate=None)
else:
    assert not sys.argv[1:]
    resume_from = None
    state = {'status': 'RUNNING', 'started': time.time(), 'gates': [],
             'operatingDataTouched': False, 'wholeProductComplete': False,
             'reason': 'One physical backend across schemas sharing the exact secret reference; EDIT_TARGET retained'}

def save():
    path.write_text(json.dumps(state, indent=2) + '\n')
modes = ['shared-postgis-clippy', 'shared-postgis-store-debug', 'identity-live-shared-postgis-debug',
         'shared-postgis-store-release', 'identity-live-shared-postgis-release',
         'shared-postgis-server-debug', 'shared-postgis-fixture-clippy', 'identity-live-shared-postgis-server-debug',
         'identity-live-shared-postgis-server-release', 'release-build']
if resume_from is not None:
    if resume_from == 'identity-live-shared-postgis-server-debug' and (E / 'shared-postgis-fixture-correction.json').exists():
        resume_from = 'shared-postgis-fixture-clippy'
    modes = modes[modes.index(resume_from):]
for mode in modes:
    state['activeGate'] = mode
    save()
    result = subprocess.run([sys.executable, '-B', str(E / 'run-change-gate.py'), mode], env=os.environ)
    state['gates'].append({'mode': mode, 'exit': result.returncode})
    if result.returncode:
        state.update(status='FAILED', failedGate=mode)
        save()
        sys.exit(result.returncode)
    state['lastSuccessfulGate'] = mode
    save()
state.update(status='SOURCE_GATES_PASS_ORIGINAL_KEY_BROWSER_RETRY_PENDING', activeGate=None)
save()
print(json.dumps(state), flush=True)
