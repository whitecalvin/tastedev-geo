from pathlib import Path
import hashlib,json,shutil,subprocess
R=Path.cwd();E=Path(__file__).resolve().parent;O=R/'resources/verification/postgis-primary-native29dc-20261102';Q=R/'resources/verification/reference3-primary-schema-current-20261102'
read=lambda p:json.loads(p.read_text(encoding='utf-8'));sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def save(p,d):p.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
a=read(Q/'artifact-reuse.json');inputs={n:sha(R/n) for n in a['source']}
delta=[n for n,h in a['source'].items() if inputs[n]!=h];assert delta==['Cargo.lock','Cargo.toml'],delta
save(E/'native-inputs.json',inputs)
history={n:sha(R/n) for n in subprocess.check_output(['git','ls-files','resources/verification'],text=True).splitlines() if (R/n).is_file()};save(E/'preservation.json',{'historicalFiles':history,'releaseNotesSha256':sha(R/'docs/releases/next.md'),'priorNativeSha256':a['sha256'],'sourceDeltaFromPriorCandidate':delta,'baselineCommit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'version':'0.2.34','scope':'Previous0.2.33 common receipt is historical, not current0.2.34 qualification. No Admin or unrelated application gate promotion.'})
binding=read(Q/'input-audit.json');base=R/'resources/verification/reference3-runtime-20261030'
for n,h in binding['libraries'].items():assert sha(base/'runtime'/n)==h,n
for n,h in binding['launcherInputs'].items():assert sha(Path(n))==h,n
assert sha(base/'launcher/ReferenceServer.class')==binding['launcherClassSha256']
save(E/'reference-binding.json',binding)
copies={}
for name in ['reference-live.py','verify.py','finish-runtime.py']:
 p=O/name;text=p.read_text(encoding='utf-8').replace(O.name,E.name)
 if name=='verify.py':
  text=text.replace("records={};values={}","records={};values={}")
  text=text.replace("child=subprocess.Popen", "env.update(TEMP=str(E/'private/tmp'),TMP=str(E/'private/tmp'),TMPDIR=str(E/'private/tmp'));child=subprocess.Popen")
 (E/name).write_text(text,encoding='utf-8',newline='\n');copies[name]={'source':p.relative_to(R).as_posix(),'sourceSha256':sha(p),'copySha256':sha(E/name)}
shutil.copy2(O/'core-equivalence.json',E/'core-equivalence.json')
save(E/'bootstrap-manifest.json',copies);save(E/'checkpoint.json',{'status':'IN_PROGRESS','finding':'A-POSTGIS-PRIMARY-KEY-DISCOVERY','version':'0.2.34','next':'Build matching Native only if unavailable; current PostGIS component gates; owned cluster copy and WFS6/anonymous3.','wholeProductComplete':False})
print(json.dumps({'nativeSourceDelta':delta,'historyFilesPreserved':len(history),'referenceLibraries':len(binding['libraries'])}),flush=True)
