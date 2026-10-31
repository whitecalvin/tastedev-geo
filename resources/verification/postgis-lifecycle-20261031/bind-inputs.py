from pathlib import Path
import hashlib,json,subprocess
R=Path.cwd();E=Path(__file__).resolve().parent
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
old=json.loads((R/'resources/verification/store-contract-20261031/artifact.json').read_text())
source={n:sha(R/n) for n in old['source']};source.update({p.relative_to(R).as_posix():sha(p) for p in (R/'crates/tastegeo-store-postgis/tests').glob('isolated_*.rs')})
p=E/'compiled-inputs.json'
if p.exists():assert source==json.loads(p.read_text()),'Compiled inputs changed; do not reuse gates'
else:p.write_text(json.dumps(source,indent=2)+'\n')
reuse=json.loads((R/'resources/verification/reference3-common-20261031/preservation-reuse.json').read_text())
versions=[]
for key in ['adminInputs','adminOutputs','historicalCanonicalFiles']:
    for n,h in reuse[key].items():
        if sha(R/n)==h:continue
        assert key=='adminInputs' and n in ['apps/admin/package.json','apps/admin/package-lock.json'],(key,n)
        raw=subprocess.check_output(['git','show','e33a5a7:'+n]);assert hashlib.sha256(raw).hexdigest()==h
        old=json.loads(raw);current=json.loads((R/n).read_text());a=old.pop('version');b=current.pop('version')
        if n.endswith('package-lock.json'):
            assert old['packages']['']['version']==a and current['packages']['']['version']==b
            del old['packages']['']['version'];del current['packages']['']['version']
        assert old==current;versions.append({'path':n,'before':a,'after':b,'sha256':sha(R/n)});reuse[key][n]=sha(R/n)
(E/'preservation-reuse.json').write_text(json.dumps({k:reuse[k] for k in ['adminInputs','adminOutputs','adminUnitTests','adminBuildId','historicalCanonicalFiles']}|{'versionOnlyChanges':versions,'scope':'Admin tests380/lint reused with exact dependency and semantic input check. Old standalone build bytes retained at its original version; not qualified as a new0.2.32 build. Native common HTTP and PostGIS tests are not reused after transport changes.'},indent=2)+'\n')
print('Compiled inputs bound; Admin inputs/outputs and historical evidence hashes unchanged.')
