from pathlib import Path
import subprocess,sys
E=Path(__file__).resolve().parent
for mode in ['debug','clippy','release','build']:
 print('PK schema gate '+mode,flush=True)
 subprocess.run([sys.executable,'-B',str(E/'gates.py'),mode],check=True)
