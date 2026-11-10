from pathlib import Path
import json,shutil,subprocess,sys
E=Path(__file__).resolve().parent
old=json.loads((E/'debug-gate.json').read_text());assert old['exit']==101 and not old['changedDuringGate']
assert 'os error 32' in (E/'debug.log').read_text(encoding='utf-8')
shutil.copy2(E/'debug.log',E/'debug-attempt1-cache-lock.log');shutil.copy2(E/'debug-gate.json',E/'debug-attempt1-cache-lock-gate.json')
sys.exit(subprocess.call([sys.executable,'-B',str(E/'native-gates.py')]))
