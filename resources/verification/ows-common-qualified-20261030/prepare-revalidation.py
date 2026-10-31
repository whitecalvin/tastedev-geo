from pathlib import Path
import hashlib,json,shutil
root=Path.cwd();raw=root/'resources/verification/ows-common-20261030'
prior=root/'resources/verification/response-resource-bounds-20261030'
frozen=root/'artifacts/build/ows-common-20261030/auth-order-final';frozen.mkdir(parents=True,exist_ok=True)
for n in ['tastegeo-server.exe','tastegeo_server.pdb']:
    p=root/'target/release-gate/release'/n
    if p.is_file():
        destination=frozen/n
        if destination.exists():assert hashlib.sha256(destination.read_bytes()).digest()==hashlib.sha256(p.read_bytes()).digest(),'Conflicting frozen artifact'
        else:shutil.copyfile(p,destination)
assert (frozen/'tastegeo-server.exe').is_file()
for n in ['prior-contract-revalidation.mjs','browser-regression.mjs']:
    s=(prior/n).read_text(encoding='utf-8-sig')
    s=s.replace('artifacts/build/catalog-visibility-20261030/legend-contract/tastegeo-server.exe',(frozen/'tastegeo-server.exe').relative_to(root).as_posix())
    s=s.replace('e2a1c5fb0b542fc0e321017ea337b68c76d263e5c9b0d13fb669ef0c106537ef',hashlib.sha256((frozen/'tastegeo-server.exe').read_bytes()).hexdigest())
    (raw/n).write_bytes(s.encode())
shutil.copyfile(root/'resources/verification/catalog-visibility-20261030/native-matrix.mjs',raw/'native-matrix.mjs')
shutil.copyfile(root/'resources/verification/catalog-visibility-20261030/reference-normalized.json',raw/'reference-normalized.json')
old=json.loads((root/'resources/verification/response-resource-bounds-qualified-20261030/response-bounds-receipt.json').read_text())
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
admin={n:v for n,v in old['inputs'].items() if n.startswith('apps/admin/') and not n.endswith('.md')}
artifacts={n:v for n,v in old['outputs'].items() if n.startswith('apps/admin/.runtime/') or n=='resources/verification/node-security-20261029/node.exe'}
assert all(sha(root/n)==v for n,v in {**admin,**artifacts}.items())
(raw/'admin-reuse.json').write_text(json.dumps({'status':'HASH_VERIFIED_REUSE','inputs':admin,'artifacts':artifacts,'provenance':'Admin375 plus last helper16/lint and final production build unchanged; current Native integration/browser runs separately','priorReceiptSha256':sha(root/'resources/verification/response-resource-bounds-qualified-20261030/response-bounds-receipt.json')},indent=2)+'\n')
(raw/'native-artifact.json').write_text(json.dumps({'artifacts':{p.relative_to(root).as_posix():sha(p) for p in frozen.iterdir() if p.is_file()}},indent=2)+'\n')
