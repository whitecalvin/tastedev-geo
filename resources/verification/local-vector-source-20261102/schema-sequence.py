from pathlib import Path
import hashlib,json,subprocess,sys,time
E=Path(__file__).resolve().parent
while not (E/'schema-debug-gate.json').exists():time.sleep(2)
g=json.loads((E/'schema-debug-gate.json').read_text(encoding='utf-8'))
assert g['exit']==0 and not g['changedDuringGate'], 'Fix failed Debug gate before resuming'
assert all(hashlib.sha256(Path(n).read_bytes()).hexdigest()==h for n,h in g['inputs'].items())
for mode in ['format-check','clippy','release','build']:
 print('Resuming server gate: '+mode,flush=True)
 subprocess.run([sys.executable,'-B',str(E/'schema-gates.py'),mode],check=True)
