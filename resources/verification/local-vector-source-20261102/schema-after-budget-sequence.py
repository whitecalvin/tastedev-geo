from pathlib import Path
import json,subprocess,sys,time
E=Path(__file__).resolve().parent
end=time.monotonic()+1800
while time.monotonic()<end:
 g=json.loads((E/'schema-debug-gate.json').read_text(encoding='utf-8'))
 if g['exit']==0 and g.get('aggregate'):break
 time.sleep(2)
else:raise TimeoutError('Current bounded Debug resume is not green')
subprocess.run([sys.executable,'-B',str(E/'schema-sequence.py')],check=True)
