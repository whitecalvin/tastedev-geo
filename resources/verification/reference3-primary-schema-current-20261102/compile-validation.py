from pathlib import Path
import json,os,shutil,subprocess,sys
R=Path.cwd();E=Path(__file__).resolve().parent
text=(R/'resources/verification/file-primary-native29dc-20261102/gates.py').read_text(encoding='utf-8').replace('A-FILE-PRIMARY-KEY-VISIBILITY','A-REFERENCE3-REVALIDATION')
(E/'native-gates.py').write_text(text,encoding='utf-8',newline='\n')
for mode in ['debug','clippy','release']:
 p=subprocess.run([sys.executable,'-B',str(E/'native-gates.py'),mode]);assert p.returncode==0,mode
