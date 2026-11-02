from pathlib import Path
import hashlib,json,subprocess,sys,time
E=Path(__file__).resolve().parent
try:
 deadline=time.monotonic()+3600
 while not (E/'schema-build-gate.json').exists():
  if time.monotonic()>deadline:raise TimeoutError('New candidate gate not ready')
  time.sleep(2)
 g=json.loads((E/'schema-build-gate.json').read_text(encoding='utf-8'))
 assert g['exit']==0 and not g['changedDuringGate']
 assert all(hashlib.sha256(Path(n).read_bytes()).hexdigest()==h for n,h in g['inputs'].items())
 for script in ['prepare-runtime.py','after.py']:
  subprocess.run([sys.executable,'-B',str(E/script)],check=True)
finally:
 (E/'reference/stop').touch()
