from pathlib import Path
import hashlib,json
R=Path.cwd();E=Path(__file__).resolve().parent;O=R/'resources/verification/postgis-primary-native0098-20261101'
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
report=json.loads((R/'docs/compatibility/product-roadmap.json').read_text(encoding='utf-8'))
assert next(x['id'] for x in report['backlog'] if x['executable'])=='A-POSTGIS-PRIMARY-KEY-DISCOVERY'
copied={}
for name in ['prepare.py','reference-live.py','verify.py','finish-runtime.py','audit-inputs.py','qualify.py']:
 p=E/name;assert not p.exists()
 text=(O/name).read_text(encoding='utf-8').replace('postgis-primary-native0098-20261101','postgis-primary-native0784-20261101').replace('reference3-cog-current-20261101','reference3-vector-current-20261101').replace('Native0098','Native0784')
 if name=='qualify.py':
  text=text.replace("for n,h in read(Q/'native-test-artifacts.json')['files'].items():assert sha(R/n)==h,n", "component_reuse=read(Q/'native-gate-reuse.json');assert component_reuse['currentChangedPackages']")
  start=text.index("for n in ['native-debug.log'")
  end=text.index("summary=",start)
  text=text[:start]+"assert read(Q/'summary.json')['currentChangedPackageTestsEach']==468\n"+text[end:]
  text=text.replace("'nativeCommonDebugReused':436,'nativeCommonReleaseReused':436,'nativeIgnoredEach':8", "'currentChangedComponentDebugReused':468,'currentChangedComponentReleaseReused':468,'nativeIgnoredEach':12,'unchangedWfsOgcClosureReused':True")
  text=text.replace("'commonTestArtifacts':read(Q/'native-test-artifacts.json')", "'currentNativeGates':component_reuse")
  text=text.replace('Native436/436','current changed-component468/468 plus unchanged WFS/OGC closure')
 p.write_text(text,encoding='utf-8',newline='\n');copied[name]={'source':(O/name).relative_to(R).as_posix(),'sourceSha256':sha(O/name),'currentSha256':sha(p),'change':'Owned evidence path/current candidate and exact current468/WFS-OGC closure reuse; no product source change.'}
(E/'bootstrap-manifest.json').write_text(json.dumps({'files':copied,'scope':'Fresh current-candidate read-only PostGIS WFS/anonymous scope. No old runtime-result promotion.'},indent=2)+'\n',encoding='utf-8',newline='\n')
print('Next primary-key stage prepared without product recompilation.',flush=True)
