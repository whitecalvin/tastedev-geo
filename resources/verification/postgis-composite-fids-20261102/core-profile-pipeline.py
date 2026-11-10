"""Resume only server gates invalidated by the explicit-history profile fix."""
from pathlib import Path
import hashlib, json, re, subprocess, sys, time
E = Path(__file__).resolve().parent
if '--await-debug' in sys.argv:
    deadline = time.monotonic() + 3600
    while not (E / 'server-debug-gate.json').exists():
        if time.monotonic() > deadline:
            raise TimeoutError('Current server Debug record not produced; inspect original runner')
        time.sleep(1)
    gate = json.loads((E / 'server-debug-gate.json').read_text())
    assert not gate['changedDuringGate'], 'Debug inputs changed during execution'
    assert all(hashlib.sha256(Path(p).read_bytes()).hexdigest() == h for p,h in gate['inputs'].items())
    assert hashlib.sha256((E / 'server-debug.log').read_bytes()).hexdigest() == gate['logSha256']
    retry = None
    if gate['exit']:
        retry = json.loads((E / 'server-debug-permission-retry.json').read_text())
        text = (E / 'server-debug.log').read_text(encoding='utf-8')
        assert sorted(re.findall(r'^test (\S+) \.\.\. FAILED', text, re.M)) == retry['tests']
        assert retry['exit'] == 0 and not retry['recompiled']
        assert hashlib.sha256(Path(retry['binary']).read_bytes()).hexdigest() == retry['binarySha256']
        assert hashlib.sha256((E / 'server-debug-permission-retry.log').read_bytes()).hexdigest() == retry['logSha256']
        assert '3 passed; 0 failed' in (E / 'server-debug-permission-retry.log').read_text()
    (E / 'server-debug-qualified.json').write_text(json.dumps({'status':'PASS','inputs':gate['inputs'],'originalGateSha256':hashlib.sha256((E/'server-debug-gate.json').read_bytes()).hexdigest(),'permissionRetry':retry,'originalFailurePreserved':True}, indent=2)+'\n')
records = []
if '--qualified-debug' in sys.argv:
    qualified = json.loads((E/'server-debug-qualified.json').read_text())
    assert qualified['status'] == 'PASS'
    assert all(hashlib.sha256(Path(p).read_bytes()).hexdigest() == h for p,h in qualified['inputs'].items())
    assert all(hashlib.sha256((E/p).read_bytes()).hexdigest() == h for p,h in qualified['evidence'].items())
if '--await-debug' in sys.argv:
    records.append({'gate':'server-debug-qualified.json','exit':0})
if '--qualified-debug' in sys.argv:
    records.append({'gate':'server-debug-qualified.json','exit':0})
for mode in ([] if any(flag in sys.argv for flag in ['--await-debug','--qualified-debug']) else ['server-debug']) + ['core-profile-clippy', 'core-profile-server-release', 'release-build']:
    result = subprocess.run([sys.executable, '-B', str(E / 'run-change-gate.py'), mode])
    records.append({'gate':mode, 'exit':result.returncode})
    (E / 'core-profile-pipeline.json').write_text(json.dumps({'status':'RUNNING' if result.returncode == 0 else 'FAILED','gates':records}, indent=2)+'\n')
    if result.returncode:
        sys.exit(result.returncode)
(E / 'core-profile-pipeline.json').write_text(json.dumps({'status':'PASS','gates':records}, indent=2)+'\n')
