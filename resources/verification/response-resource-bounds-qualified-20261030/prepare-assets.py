from pathlib import Path
import shutil,json,hashlib
root=Path.cwd()
raw=root/'resources/verification/response-resource-bounds-20261030'
dist=root/'apps/admin/.runtime/response-resource-bounds-20261030'
dest=dist/'standalone/.runtime/response-resource-bounds-20261030/static'
shutil.copytree(dist/'static',dest,dirs_exist_ok=True)
shutil.copytree(root/'apps/admin/public',dist/'standalone/public',dirs_exist_ok=True)
shutil.copyfile(dist/'standalone/server.js',dist/'standalone/server.cjs')
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
assert all(sha(p)==sha(dest/p.relative_to(dist/'static')) for p in (dist/'static').rglob('*') if p.is_file())
(raw/'asset-preparation.json').write_text(json.dumps({'staticHashesMatch':True,'buildId':(dist/'BUILD_ID').read_text().strip()})+'\n')
auth=root/'resources/verification/response-resource-bounds-auth-final-20261030'
auth.mkdir(exist_ok=True)
for n in ['prior-auth-store-revalidation.mjs','prior-connection-revalidation.mjs']: shutil.copyfile(raw/n,auth/n)
