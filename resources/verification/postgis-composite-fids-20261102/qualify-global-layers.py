"""Bind the new global REST routes to current source, real responses, two restarts and preserved state."""
from pathlib import Path
import hashlib,json,os,subprocess,uuid,urllib.request
E=Path(__file__).resolve().parent;R=Path.cwd();sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
a=json.loads((E/'artifact.json').read_text());n=json.loads((E/'native-live.json').read_text());assert a['sha256']==n['nativeSha256'] and sha(R/a['path'])==a['sha256']
for name,h in a['source'].items():assert sha(R/name)==h,name
with urllib.request.urlopen(n['baseUrl']+'/health/ready',timeout=5) as response:assert response.status==200
ps='C:/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'
path=subprocess.check_output([ps,'-NoProfile','-Command',f"$p=Get-CimInstance Win32_Process -Filter 'ProcessId={int(n['pid'])}'; if($p){{$p.ExecutablePath}}"],text=True).strip()
assert Path(path).resolve()==(R/a['path']).resolve()
binding=json.loads((E/'reference-binding.json').read_text());reference_base=R/'resources/verification/reference3-runtime-20261030'
for name,h in binding['libraries'].items():assert sha(reference_base/'runtime'/name)==h,name
for name,h in binding['launcherInputs'].items():assert sha(Path(name))==h,name
assert sha(reference_base/'launcher/ReferenceServer.class')==binding['launcherClassSha256']
proofs=[]
for p in sorted(E.glob('native-global-layer-stop-proof-*.json')):
 proof=json.loads(p.read_text())
 if proof['afterSha256']!=a['sha256']:continue
 for name,h in proof['retainedInputs'].items():assert sha(E/name)==h,name
 proofs.append({'path':p.name,'sha256':sha(p)})
assert len(proofs)==3
modes=['global-layers-clippy','global-layers-debug','global-layers-release','global-layers-preconditions-release','release-build'];gates={}
for mode in modes:
 p=E/(mode+'-gate.json');g=json.loads(p.read_text());assert g['exit']==0 and not g['changedDuringGate']
 for name,h in g['inputs'].items():assert sha(R/name)==h,name
 assert sha(E/(mode+'.log'))==g['logSha256']
 if mode=='global-layers-debug':assert g['passed']==314 and g['ignored']==9
 if mode=='global-layers-release':assert g['passed']==6
 if mode=='global-layers-preconditions-release':assert g['passed']==4 and g['optimizedProducer']['binaryUnchanged']
 gates[mode]={'record':p.name,'sha256':sha(p),'passed':g.get('passed'),'ignored':g.get('ignored')}
prefix=a['sha256'][:8];native=[f'global-layer-native-{prefix}.json',f'global-layer-native-extensionless-{prefix}.json',f'global-layer-native-recursive-{prefix}.json']
references=['global-layer-reference-global_d93835f10c824c95.json','global-layer-reference-extensionless-global_8539c587e163465a.json','global-layer-reference-recursive-global_b788d96e0a684b01.json'];native_count=0;reference_count=0
for name,reference in zip(native,references):
 g=json.loads((E/name).read_text());ref=json.loads((E/reference).read_text())
 assert g['status']=='SCOPED_HTTP_MATCH' and g['nativeSha256']==a['sha256'] and g['referenceEvidenceSha256']==sha(E/reference)
 assert g['originalRowsPreserved'] and g['actualConcurrentGlobalWorkspaceStatuses']==[200,412] and g['staleEtagRejected']
 assert ref['status']=='SCOPED_REFERENCE_OBSERVED' and ref['originalRowsPreserved']
 for record in [g,ref]:
  for request in record['requests']:
   if 'body' in request:assert sha(E/request['body'])==request['sha256']
 native_count+=len(g['requests']);reference_count+=len(ref['requests'])
persistence_path=E/(f'global-layer-persistence-{prefix}.json');persistence=json.loads(persistence_path.read_text());assert persistence['status']=='SCOPED_PERSISTENCE_VERIFIED' and persistence['nativeSha256']==a['sha256']
assert len({persistence['beforePid'],persistence['afterFirstRestartPid'],persistence['afterSecondRestartPid']})==3 and persistence['afterSecondRestartPid']==n['pid']
for request in persistence['requests']:assert sha(E/request['body'])==request['sha256']
assert sha(E/'private/native/auth.json')==persistence['authSha256'] and sha(E/'private/environment.json')==persistence['environmentSha256']
native_count+=len(persistence['requests']);assert native_count==86 and reference_count==36
old=json.loads((E/'HANDLE-QUALIFICATION-20261106.json').read_text())
d=json.loads((E/'private/environment.json').read_text());env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))};env['PGCLIENTENCODING']='UTF8'
psql=['resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe','-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(q):return subprocess.check_output(psql,input=q.encode(),env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve();assert sql('SELECT marker FROM public.test_environment')==d['marker']
data={}
for table,expected in old['data'].items():
 rows=int(sql('SELECT count(*) FROM composite.'+table));h=hashlib.sha256(sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.'+table+' t').encode()).hexdigest()
 assert rows==expected['rows'] and h==expected['sha256'],table;data[table]={'rows':rows,'sha256':h}
for table in ['generated_assets','derived_assets','literal_default_assets']:assert sql('SELECT count(*) FROM composite.'+table)=='0'
assert sql('SELECT generation FROM tastegeo_edit.recovery')==d['generation'] and sql('SELECT phase FROM tastegeo_edit.recovery')=='normal'
restart=json.loads((E/'handle-restart-628931a0.json').read_text());ri=json.loads((E/restart['input']).read_text());key=ri['key'];assert str(uuid.UUID(key))==key
remaining=sql("SELECT COALESCE(jsonb_agg(to_jsonb(t) ORDER BY key),'[]')::text FROM tastegeo_edit.operations t WHERE key <> '"+key+"'")
assert hashlib.sha256(remaining.encode()).hexdigest()==restart['oldReceiptsSha256']
assert hashlib.sha256(sql("SELECT result FROM tastegeo_edit.operations WHERE key='"+key+"'").encode()).hexdigest()==restart['resultSha256']
for key,expected in old['retainedAdminIntents'].items():
 assert str(uuid.UUID(key))==key;base=E/'private/admin-refresh/edit-operations'
 assert sha(base/(key+'.json'))==expected['metadataSha256'] and sha(base/(key+'.query.json'))==expected['querySha256']

report={'status':'SCOPED_IMPLEMENTED_DEV_VERIFIED','finding':'C-REST-GLOBAL-LAYER-MUTATIONS','verificationProfile':'server-only','nativeSha256':a['sha256'],'nativeSourceMatchesRuntime':True,'version':a['version'],'baselineCommit':a['baselineCommit'],'gateRecords':gates,'nativeActualHttpRequests':native_count,'referenceActualHttpRequests':reference_count,'actualRecords':{name:sha(E/name) for name in native+references+[persistence_path.name]},'ownedStops':proofs,'referenceBinding':{'path':'reference-binding.json','sha256':sha(E/'reference-binding.json'),'librariesChecked':len(binding['libraries']),'launcherInputsChecked':len(binding['launcherInputs'])},'originalData':data,'otherThreeTablesEmpty':True,'oldNativeReceiptsAndAdminIntentsUnchanged':True,'authAndRecoveryConfigurationUnchanged':True,'recoveryGenerationAndNormalPhaseUnchanged':True,'operatingDataTouched':False,'implementedContracts':['Global qualified and unique local layer PUT/DELETE delegate to existing workspace authorization, persistence, recovery and precondition handling.','Explicit JSON/XML and extensionless Content-Type input paths work; normal delete preserves the resource and recursive delete removes it without deleting source rows.','Actual reader403/anonymous401, concurrent global/workspace200/412 and stale ETag rejection.','Two actual same-binary restarts preserve modifications, reject old catalog tokens and retain deletion.'],'scopeLimits':['Normal pinned-oracle alias contracts and this owned PostGIS backend. Not a claim for every REST field/media/error profile.','Fail-closed ambiguous names and target-workspace permissions have current Debug/Release router evidence; broader pinned ambiguous/default-namespace and referenced-group cascade behavior remain unqualified.','Unchanged Admin has no new source/UI build; prior browser workflows retain their producer-bound scope.','Unicode PK-column publication/query gap is independently confirmed, still unimplemented and retained in the full composite-key scope.'],'wholeFindingFamilyComplete':False,'wholeProductComplete':False,'packageInstallDeployPerformed':False}
p=E/'GLOBAL-LAYER-QUALIFICATION-20261106.json';assert not p.exists();p.write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
immutable=E/('artifact-'+a['sha256']+'.json')
if immutable.exists():assert immutable.read_bytes()==(E/'artifact.json').read_bytes()
else:immutable.write_bytes((E/'artifact.json').read_bytes())
live_snapshot=E/('global-layer-qualified-live-'+prefix+'.json');assert not live_snapshot.exists();live_snapshot.write_text(json.dumps(n,indent=2)+'\n')
print(json.dumps({k:report[k] for k in ['status','nativeSha256','nativeActualHttpRequests','referenceActualHttpRequests','oldNativeReceiptsAndAdminIntentsUnchanged','wholeProductComplete']}))
