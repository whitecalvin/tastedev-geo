"""Bind final literal-FID source and runtime to actual requests and preserved state."""
from pathlib import Path
import hashlib,json,os,subprocess,uuid
E=Path(__file__).resolve().parent;sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
a=json.loads((E/'artifact.json').read_text());n=json.loads((E/'native-live.json').read_text());assert a['sha256']==n['nativeSha256'] and sha(Path(a['path']))==a['sha256']
for name,h in a['source'].items():assert sha(Path(name))==h,name
stop=json.loads((E/'native-literal-fid-stop-proof.json').read_text())
for name,h in stop['retainedInputs'].items():assert sha(E/name)==h,name
gates=['stored-query-clippy','stored-query-wfs-debug','stored-query-server-debug','stored-query-wfs-release','stored-query-server-release','release-build']
gate_records={}
for mode in gates:
 p=E/(mode+'-gate.json');g=json.loads(p.read_text());assert g['exit']==0 and not g['changedDuringGate']
 for name,h in g['inputs'].items():assert sha(Path(name))==h,name
 assert sha(E/(mode+'.log'))==g['logSha256'];gate_records[mode]={'record':p.name,'sha256':sha(p),'passed':g.get('passed'),'ignored':g.get('ignored')}
prefix=a['sha256'][:8];actual=[f'fixed-stored-query-{prefix}.json',f'fixed-query-namespaces-{prefix}.json',f'qualified-fids-{prefix}.json',f'literal-fid-writes-{prefix}.json']
http={'native':0,'reference':0}
for name in actual:
 g=json.loads((E/name).read_text());assert g['status']=='PASS' and g['nativeSha256']==a['sha256']
 for request in g['requests']:
  assert sha(E/request['body'])==request['sha256'];http[request.get('product','native')]+=1
 if 'referenceRecord' in g:assert sha(E/g['referenceRecord'])==g['referenceRecordSha256']
 if 'baseline' in g:assert sha(E/g['baseline'])==g['baselineSha256']
assert sum(json.loads((E/name).read_text()).get('matchingConditions',0) for name in actual[:3])==31
assert len(json.loads((E/actual[3]).read_text())['cases'])==12
assert http=={'native':43,'reference':6},http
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
report={'status':'SCOPED_IMPLEMENTED_DEV_VERIFIED','finding':'B-WFS-FID-LITERAL-MATCHING','verificationProfile':'server-only','nativeSha256':a['sha256'],'nativeSourceMatchesRuntime':True,'version':a['version'],'baselineCommit':a['baselineCommit'],'readConditions':31,'writeConditions':12,'httpRequests':http,'gateRecords':gate_records,'actualRecordHashes':{p:sha(E/p) for p in actual},'producerScopeRecord':{'path':'literal-fid-producer-scope.json','sha256':sha(E/'literal-fid-producer-scope.json')},'originalData':data,'otherThreeTablesEmpty':True,'oldNativeReceiptsAndAdminIntentsUnchanged':True,'authAndRecoveryConfigurationUnchanged':True,'recoveryGenerationAndNormalPhaseUnchanged':True,'operatingDataTouched':False,'implementedContracts':['Emitted local FIDs remain valid; different namespace-qualified IDs cannot select, update or delete the row.','KVP/XML namespace hints do not redirect literal fixed stored-query prefixes.','Unresolved fixed targets return NotFound/GetFeature; known empty JSON and GML profiles retain their distinct responses.'],'scopeLimits':['Protocol1.0/1.1/2.0 and owned PostGIS fixtures; not a claim for every data type, filter form or whole legacy payload schema.','Unchanged handle/receipt/recovery and Admin evidence retain their original producer scope; no whole-candidate regression count is synthesized.','Other extension/community and external acceptance remain under the full roadmap.'],'wholeFindingFamilyComplete':False,'wholeProductComplete':False,'packageInstallDeployPerformed':False}
p=E/'LITERAL-FID-QUALIFICATION-20261106.json';assert not p.exists();p.write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
print(json.dumps({k:report[k] for k in ['status','nativeSha256','readConditions','writeConditions','httpRequests','oldNativeReceiptsAndAdminIntentsUnchanged','wholeProductComplete']}))
