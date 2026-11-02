from pathlib import Path
import hashlib,json,shutil,subprocess,sys
R=Path.cwd();E=Path(__file__).resolve().parent;O=R/'resources/verification/reference3-local-vector-current-20261102'
p=O/'reference-unused-namespace-probe.json';receipt=json.loads((O/'a-reference3-revalidation-receipt.json').read_text());assert hashlib.sha256(p.read_bytes()).hexdigest()==receipt['outputs'][p.relative_to(R).as_posix()];shutil.copy2(p,E/p.name)
if not (E/'matrix-attempt1-missing-probe.log').exists():shutil.copy2(E/'matrix.log',E/'matrix-attempt1-missing-probe.log')
else:shutil.copy2(E/'matrix.log',E/'matrix-attempt2-wrapper.log')
text=(E/'measure-root.py').read_text();spawn="p=subprocess.Popen([str(exe)],cwd=R,env=env,stdout=(state/'server.log').open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)"
assert spawn in text
text=text.replace(spawn,'',1).replace('state=E/label;','state=E/(label+\'-matrix-resume\');',1).replace('\ntry:\n','\n'+spawn+'\ntry:\n',1)
__import__('ast').parse(text)
(E/'measure-root-resume.py').write_text(text,encoding='utf-8',newline='\n')
a=json.loads((E/'artifact-reuse.json').read_text())
with (E/'matrix.log').open('wb') as log:p=subprocess.run([sys.executable,'-B',str(E/'measure-root-resume.py'),'current',str(R/a['path'])],stdout=log,stderr=subprocess.STDOUT)
(E/'matrix-resume.json').write_text(json.dumps({'exit':p.returncode,'inputCorrection':'Missing immutable unused-namespace probe copied with receipt hash verified. Spawn moved after fixture preconditions; failed owned orphan cleaned.','operationalDataTouched':False})+'\n',encoding='utf-8');sys.exit(p.returncode)
