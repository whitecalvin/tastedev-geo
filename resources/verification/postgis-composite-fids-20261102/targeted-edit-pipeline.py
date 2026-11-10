"""Run only Server gates invalidated by targeted recovery lookup source changes."""
from pathlib import Path
import json
import os
import subprocess
import sys
import time

E = Path(__file__).resolve().parent
path = E / 'targeted-edit-pipeline.json'
modes = ['targeted-edit-clippy', 'targeted-edit-debug', 'targeted-edit-release', 'release-build']
if path.exists():
    assert '--resume' in sys.argv
    state = json.loads(path.read_text())
    assert state['status'] == 'FAILED'
    failed = state['failedGate']
    state.setdefault('attempts', []).append({'gates': state['gates'], 'failedGate': failed})
    modes = modes[modes.index(failed):]
    state.update(status='RUNNING', gates=[], resumed=time.time())
else:
    state = {'status': 'RUNNING', 'started': time.time(), 'gates': [],
             'operatingDataTouched': False, 'wholeProductComplete': False,
             'reason': 'Actual two-store Admin prepare503: capability target set differed from read transaction target set'}
def save():
    path.write_text(json.dumps(state, indent=2) + '\n')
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
state.update(status='SOURCE_GATES_PASS_ACTUAL_BROWSER_RETRY_PENDING', activeGate=None)
save()
print(json.dumps(state), flush=True)
