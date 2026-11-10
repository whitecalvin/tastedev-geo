from pathlib import Path
import ast,json,subprocess,sys
E=Path(__file__).resolve().parent
for name in ['admin-build.py','qualify-current.py']:
 p=E/name;text=p.read_text(encoding='utf-8')
 if name=='admin-build.py':
  if "'--webpack'" not in text:text=text.replace("str(A/'node_modules/next/dist/bin/next'),'build'","str(A/'node_modules/next/dist/bin/next'),'build','--webpack'")
  assert "'--webpack'" in text
  text=text.replace("shutil.copytree(root/'static',standalone/dist/'static')","shutil.copytree(root/'static',standalone/dist/'static',dirs_exist_ok=True)").replace("shutil.copytree(A/'public',standalone/'public')","shutil.copytree(A/'public',standalone/'public',dirs_exist_ok=True)")
 else:
  text=text.replace("O=R/'resources/verification/reference3-local-vector-current-20261102'","O=R/'resources/verification/reference3-primary-schema-current-20261102'")
 p.write_text(text,encoding='utf-8',newline='\n');ast.parse(text)
for mode in ['debug','clippy','release']:
 print('Current Native gate '+mode,flush=True)
 p=subprocess.run([sys.executable,'-B',str(E/'native-gates.py'),mode]);assert p.returncode==0,mode
