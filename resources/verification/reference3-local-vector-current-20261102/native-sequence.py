from pathlib import Path
import subprocess,sys
E=Path(__file__).resolve().parent
for mode in ['debug','clippy','release']:
 print('Native common gate '+mode,flush=True)
 subprocess.run([sys.executable,'-B',str(E/'native-gates.py'),mode],check=True)
