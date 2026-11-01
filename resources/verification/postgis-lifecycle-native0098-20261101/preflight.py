from pathlib import Path
import hashlib,json,subprocess
R=Path.cwd();E=Path(__file__).resolve().parent;Q=R/'resources/verification/reference3-cog-current-20261101';K=R/'resources/verification/postgis-primary-native0098-20261101'
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
a=read(Q/'artifact-reuse.json');assert sha(R/a['path'])==a['sha256'];assert all(sha(R/n)==h for n,h in a['source'].items())
(E/'artifact.json').write_text(json.dumps(a,indent=2)+'\n')
reuse=read(K/'preservation-reuse.json')
for group in ['adminInputs','adminOutputs','historicalCanonicalFiles']:
 for n,h in reuse[group].items():assert sha(R/n)==h,n
for p in K.iterdir():
 if p.is_file():reuse['historicalCanonicalFiles'][p.relative_to(R).as_posix()]=sha(p)
assert sha(R/'docs/releases/next.md')==reuse['releaseNotesUnchangedSha256']
(E/'preservation-reuse.json').write_text(json.dumps(reuse,indent=2)+'\n')
(E/'core-equivalence.json').write_bytes((Q/'core-equivalence.json').read_bytes())
(E/'checkpoint.json').write_text(json.dumps({'status':'IN_PROGRESS','finding':'A-POSTGIS-CONNECTION-LIFECYCLE','baseline':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'nativeSha256':a['sha256'],'next':'Create new owned cluster, verify current connection deadline/cancel/DB restart/TLS scenarios.','packageInstallDeployment':False},indent=2)+'\n')
print('Native0098 and current Admin hashes verified; historical records preserved.')
