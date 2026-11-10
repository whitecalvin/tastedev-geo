"""One current-source composite workflow phase gate, preserving all prior evidence."""
from pathlib import Path
import hashlib
import json
import os
import subprocess
import sys
import time

R = Path.cwd()
E = Path(__file__).resolve().parent
path = E / 'shared-postgis-phase-pipeline.json'
modes = ['shared-postgis-phase-clippy', 'shared-postgis-phase-debug', 'shared-postgis-phase-release']
if path.exists():
    assert sys.argv[1:] == ['--resume']
    state = json.loads(path.read_text())
    assert state['status'] == 'FAILED'
    start = modes.index(state['failedGate'])
    state.setdefault('attempts', []).append({'failedGate': state['failedGate'],
                                           'gates': state['gates'], 'time': time.time()})
    state['gates'] = [g for g in state['gates'] if g['exit'] == 0]
    state.update(status='RUNNING', failedGate=None)
else:
    assert not sys.argv[1:]
    start = 0
    state = {'status': 'RUNNING', 'gates': [], 'started': time.time(),
             'reason': 'Actual registration/edit/original-key recovery/duplicate retry/two-browser conflicts now pass. One phase gate for current common catalog/WFS/storage/recovery boundaries.',
             'wholeProductComplete': False, 'operatingDataTouched': False,
             'packageInstallDeploymentVersionTagCommitPush': False}


def save():
    path.write_text(json.dumps(state, indent=2) + '\n')


artifact = json.loads((E / 'artifact.json').read_text())
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
assert sha(R / artifact['path']) == artifact['sha256']
assert all(sha(R / name) == digest for name, digest in artifact['source'].items())
state['nativeSha256'] = artifact['sha256']
for mode in modes[start:]:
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
assert all(sha(R / name) == digest for name, digest in artifact['source'].items())
assert sha(R / artifact['path']) == artifact['sha256']
state.update(status='CURRENT_SOURCE_PHASE_GATES_PASS_REQUIREMENT_AUDIT_REQUIRED', activeGate=None,
             existingReleaseBuildReused=True, sourceMatchedAtEnd=True)
save()
print(json.dumps(state), flush=True)
