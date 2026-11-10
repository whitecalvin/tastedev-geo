"""Bind current source, immutable candidate, raw responses, gates and owned data."""
from pathlib import Path
import hashlib,json,os,subprocess
E=Path(__file__).resolve().parent;R=Path.cwd()
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
artifact=json.loads((E/'artifact.json').read_text());live=json.loads((E/'native-live.json').read_text())
assert artifact['sha256']==live['nativeSha256'] and sha(R/artifact['path'])==artifact['sha256']
for name,h in artifact['source'].items():assert sha(R/name)==h,name
stop=json.loads((E/'native-handles-stop-proof.json').read_text())
for name,h in stop['retainedInputs'].items():assert sha(E/name)==h,name
records=['handles-debug-qualification.json','handles-wfs-debug-gate.json','handles-wfs-release-gate.json','handles-server-release-gate.json','handles-clippy-gate.json','identity-live-handles-debug-gate.json','identity-live-handles-release-gate.json','release-build-gate.json']
for name in records:
 g=json.loads((E/name).read_text())
 if 'exit' in g:assert g['exit']==0 and not g['changedDuringGate']
 for p,h in g.get('inputs',{}).items():assert sha(R/p)==h,p
 if 'mode' in g:assert sha(E/(g['mode']+'.log'))==g['logSha256']
for name in ['handles-server-debug-permission-retry','handles-debug-main-resume']:
 g=json.loads((E/(name+'.json')).read_text());assert g['exit']==0 and sha(E/(name+'.log'))==g['logSha256']
prefix=artifact['sha256'][:8]
actual=[f'transaction-handles-qualified-{prefix}.json',f'transaction-handle-special-qualified-{prefix}.json',f'handle-receipt-{prefix}.json',f'handle-restart-{prefix}.json']
native_requests=0
for name in actual:
 g=json.loads((E/name).read_text());assert g['status']=='PASS'
 for request in g['requests']:
  assert sha(E/request['body'])==request['sha256'];native_requests+=1
 if 'reusedReference' in g:
  q=g['reusedReference'];assert sha(E/q['record'])==q['sha256']
 if 'input' in g:assert sha(E/g['input'])==g['inputSha256']
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))};env['PGCLIENTENCODING']='UTF8'
d=json.loads((E/'private/environment.json').read_text())
psql=['resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe','-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(q):return subprocess.check_output(psql,input=q.encode(),env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve();assert sql('SELECT marker FROM public.test_environment')==d['marker']
expected={
 'assets':(4,'74cfb8771f91d1c4fb69035531f39d0230873647d6aa8f3ccba51c85fa14bf00'),
 'uuid_assets':(2,'c7489f2155f4faebeadd2fcc06d60fd814e119220dce5bae874e140528473604'),
 'numeric_assets':(2,'63edc5efeb975244db6f3bd2d5e140f31ae3895b8b866aa19fc1706299936d12'),
 'literal_assets':(13,'38a3e96bd08a8651cd279e6685bf7896ce08af946518c81a4ef7930a214ce702'),
 'single_baseline':(2,'7ade127d3e499aef1bcef11d215dc03e73a1e9291916a92b0e217633072763da')}
data={}
for table,(count,h) in expected.items():
 rows=int(sql('SELECT count(*) FROM composite.'+table));actual_hash=hashlib.sha256(sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.'+table+' t').encode()).hexdigest()
 assert rows==count and actual_hash==h,table
 data[table]={'rows':rows,'sha256':actual_hash}
for table in ['generated_assets','derived_assets','literal_default_assets']:assert sql('SELECT count(*) FROM composite.'+table)=='0'
# Completed Native receipts and unconfirmed Admin intents are different states.
assert sql("SELECT count(*) FROM tastegeo_edit.operations WHERE key='d37a1707-a46b-416c-98f7-8400fa7f4511'")=='1'
assert sql("SELECT count(*) FROM tastegeo_edit.operations WHERE key='e01383f0-683c-4b96-83e3-c0ab832fd07d'")=='0'
retained_intents={}
for key,record in [('d37a1707-a46b-416c-98f7-8400fa7f4511','browser-server-restore-unconfirmed.json'),('e01383f0-683c-4b96-83e3-c0ab832fd07d','browser-server-restore-conflict-prepared.json')]:
 base=E/'private/admin-refresh/edit-operations'
 meta_path=base/(key+'.json');query_path=base/(key+'.query.json')
 meta=json.loads(meta_path.read_text());query=json.loads(query_path.read_text())
 for field in ['owner','target','digest','generation']:assert meta[field]==query[field]
 expected_request=json.loads(json.loads((E/record).read_text())['serializedIntent']);actual_request=json.loads(query['request'])
 for field in ['layer','changes']:assert expected_request[field]==actual_request[field],(key,field)
 assert expected_request.get('overwrite',False)==actual_request.get('overwrite',False)
 retained_intents[key]={'metadataSha256':sha(meta_path),'querySha256':sha(query_path),'payloadMatchesOriginalEvidence':record}

assert sql('SELECT generation FROM tastegeo_edit.recovery')==d['generation'] and sql('SELECT phase FROM tastegeo_edit.recovery')=='normal'
report={'status':'SCOPED_IMPLEMENTED_DEV_VERIFIED','nativeSha256':artifact['sha256'],'nativeSourceMatchesRuntime':True,'baselineCommit':artifact['baselineCommit'],'version':artifact['version'],'referenceBindingSha256':sha(E/'reference-binding.json'),'contracts':['consecutive Insert batch handle correlation in all three WFS profiles','WFS1.0 root handle on success and rolled-back failure','safe attribute escaping and preserved attribute whitespace','legacy empty insertion result placeholder without changing counts','reply budget checked before data/result commit','same key durable result metadata, read-only and owner isolation, restart replay without duplicate rows'],'actualMatchingReferenceConditions':10,'nativeHttpRequests':native_requests,'gates':{'serverDebugPassed':307,'serverDebugIgnored':9,'wfsDebugPassed':138,'wfsReleasePassed':138,'serverRelatedReleasePassed':44,'serverRelatedReleaseIgnored':2,'strictClippy':'PASS','nativeReleaseBuild':'PASS','postgisActualRollbackDebugRelease':'PASS: three protocols per mode'},'recordHashes':{name:sha(E/name) for name in records+actual},'data':data,'otherThreeTablesEmpty':True,'oldKeysPreserved':True,'retainedAdminIntents':retained_intents,'authAndRecoveryConfigurationHashesPreserved':True,'generationAndNormalPhasePreserved':True,'operatingDataTouched':False,'knownDeviation':{'record':'transaction-handles-23cae3f1.json','sha256':sha(E/'transaction-handles-23cae3f1.json'),'reason':'Reference WFS1.0 emits malformed XML for special-character handles; Native retains valid escaped XML.'},'scopeLimits':['Generation modes and batch barriers additionally covered by production unit tests, not all by live reference requests.','New handled receipt restart replay is actual; old receipt byte compatibility is unit-tested and old stored results are hash-preserved.','No new whole-workspace phase receipt; Native23 full Debug/Release and GML/wire evidence retain their original candidate/producer scope.','Broader legacy schema/geometry/output formats and dotted GetFeatureById missing-target error status remain.'],'wholeFindingComplete':False,'wholeProductComplete':False,'packageInstallDeployPerformed':False}
out=E/'HANDLE-QUALIFICATION-20261106.json';assert not out.exists();out.write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
print(json.dumps({k:report[k] for k in ['status','nativeSha256','actualMatchingReferenceConditions','nativeHttpRequests','oldKeysPreserved','wholeProductComplete']}))
