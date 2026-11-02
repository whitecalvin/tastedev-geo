"""Repeat the single incomplete Admin gate to distinguish transient file contention."""
from pathlib import Path
import hashlib,json,os,shutil,subprocess,time
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
assert read(E/'admin-current-shutdown.json')['ownedProcessesExited']
source=E/'admin-current';destination=E/'failed-fixtures/admin-current'
assert source.resolve().is_relative_to(E.resolve()) and destination.resolve().is_relative_to(E.resolve())
assert not destination.exists();destination.parent.mkdir(exist_ok=True);shutil.move(source,destination)
(E/'admin.log').rename(E/'admin-attempt1-windows-rename.log')
a=read(E/'artifact-reuse.json');node=R/'resources/verification/node-security-20261029/node.exe'
env=dict(os.environ,PYTHONUTF8='1',VISIBILITY_NATIVE_EXE=str(R/a['path']),VISIBILITY_NATIVE_SHA256=a['sha256'],TSX_TSCONFIG_PATH=str(R/'apps/admin/tsconfig.json'))
cmd=[str(node),'--import',(R/'apps/admin/node_modules/tsx/dist/loader.mjs').as_uri(),str(E/'contracts.mjs'),'after','admin-current']
start=time.monotonic()
with (E/'admin.log').open('wb') as log:p=subprocess.run(cmd,env=env,stdout=log,stderr=subprocess.STDOUT)
d={'name':'admin','exit':p.returncode,'seconds':round(time.monotonic()-start,2),'logSha256':hashlib.sha256((E/'admin.log').read_bytes()).hexdigest(),
 'priorFailure':'Windows EPERM replacing owned test connection file. Failed process group stopped and private original fixture retained. No application source or retry policy change without reproducible evidence.',
 'scope':'Only incomplete Admin gate repeated; passed Native matrix/visibility/workspace/configuration/common groups are retained.'}
(E/'admin-resume-gate.json').write_text(json.dumps(d,indent=2)+'\n',encoding='utf-8',newline='\n');print(json.dumps(d),flush=True)
raise SystemExit(p.returncode)
