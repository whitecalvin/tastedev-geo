"""Replay the recorded fixed-reference alias contract against a current source-bound Native."""
from pathlib import Path
import concurrent.futures,hashlib,json,os,subprocess,sys,threading,urllib.request,urllib.error
E=Path(__file__).resolve().parent;R=Path.cwd();sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
reference_path=E/(sys.argv[1] if len(sys.argv)>1 else 'global-layer-reference-global_d93835f10c824c95.json');reference=json.loads(reference_path.read_text())
n=json.loads((E/'native-live.json').read_text());artifact=json.loads((E/'artifact.json').read_text());auth=json.loads((E/'private/native/auth.json').read_text());d=json.loads((E/'private/environment.json').read_text())
assert n['nativeSha256']==artifact['sha256']==sha(R/artifact['path'])
for name,h in artifact['source'].items():assert sha(R/name)==h,name
for q in reference['requests']:assert sha(E/q['body'])==q['sha256']
base=n['baseUrl'];assert base.startswith('http://127.0.0.1:')
prefix='global-layer-native-'+('recursive-' if 'recursive' in reference_path.name else '')+('extensionless-' if 'extensionless' in reference_path.name else '')+n['nativeSha256'][:8];out=E/(prefix+'.json');assert not out.exists()
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))};env['PGCLIENTENCODING']='UTF8'
psql=['resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe','-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(q):return subprocess.check_output(psql,input=q.encode(),env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve();assert sql('SELECT marker FROM public.test_environment')==d['marker']
def snapshot():return hashlib.sha256(sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.assets t').encode()).hexdigest()
before=snapshot();assert before==reference['beforeRowsSha256']
state={'status':'RUNNING','nativeSha256':n['nativeSha256'],'referenceEvidenceSha256':sha(reference_path),'requests':[],'beforeRowsSha256':before,'operatingDataTouched':False,'wholeProductComplete':False}
def save():out.write_text(json.dumps(state,indent=2)+'\n',encoding='utf-8')
record_lock=threading.Lock()
def request(q,role='admin',extra=None):
 headers={'Content-Type':q['media']}
 if role is not None:headers['Authorization']='Bearer '+auth[role]
 headers.update(extra or {})
 body=q['request'];body=body.encode() if isinstance(body,str) else None
 try:
  with urllib.request.urlopen(urllib.request.Request(base+q['path'],data=body,headers=headers,method=q['method']),timeout=40) as r:status,raw,response_headers=r.status,r.read(),dict(r.headers)
 except urllib.error.HTTPError as ex:status,raw,response_headers=ex.code,ex.read(),dict(ex.headers)
 with record_lock:
  f=prefix+'-'+str(len(state['requests']))+'.bin';(E/f).write_bytes(raw)
  state['requests'].append({'method':q['method'],'path':q['path'],'role':role,'status':status,'body':f,'sha256':sha(E/f),'referenceBodySha256':q.get('sha256')});save()
 assert snapshot()==before
 return status,raw,{k.lower():v for k,v in response_headers.items()}
created=False;name=reference['alias'];ft='/rest/workspaces/qa/datastores/composite_visibility_20261103/featuretypes/'+name+'.json'
try:
 for i,q in enumerate(reference['requests']):
  if i==2:
   assert request(q,'reader')[0]==403
   deny=dict(q,method='DELETE',request=None);assert request(deny,'reader')[0]==403
   assert request(q,None)[0]==401 and request(deny,None)[0]==401
  if i==4:
   read={'method':'GET','path':'/rest/layers/qa:'+name+'.json','request':None,'media':'application/json'}
   status,raw,h=request(read);assert status==200 and json.loads(raw)['layer']['queryable'] is False
   token={'x-tastegeo-catalog-version':h['x-tastegeo-catalog-version']}
   a={'method':'PUT','path':'/rest/layers/qa:'+name,'request':'{"layer":{"queryable":true}}','media':'application/json'}
   b={'method':'PUT','path':'/rest/workspaces/qa/layers/'+name+'.xml','request':'<layer><queryable>true</queryable></layer>','media':'application/xml'}
   with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
    futures=[pool.submit(request,v,'admin',token) for v in [a,b]]
    statuses=sorted(f.result()[0] for f in futures)
   assert statuses==[200,412],statuses
   stale=dict(a,request='{"layer":{"queryable":false}}')
   assert request(stale,extra={'if-match':h['etag']})[0]==412
   status,raw,_=request(read);assert status==200 and json.loads(raw)['layer']['queryable'] is True
   state['actualConcurrentGlobalWorkspaceStatuses']=statuses;state['staleEtagRejected']=True;save()
  status,raw,_=request(q);assert status==q['status'],(i,status,q['status'])
  if q['method']=='POST':created=True
  if q['method']=='GET' and status==200 and '/rest/layers/' in q['path']:
   expected=json.loads((E/q['body']).read_bytes())['layer'];actual=json.loads(raw)['layer']
   assert actual['queryable']==expected['queryable']
 state['status']='SCOPED_HTTP_MATCH'
except Exception as ex:
 state.update(status='FAILED',failureType=type(ex).__name__,failure=str(ex));raise
finally:
 if created:
  for path in ['/rest/workspaces/qa/layers/'+name+'.json',ft]:
   request({'method':'DELETE','path':path,'request':None,'media':'application/json'})
  assert request({'method':'GET','path':ft,'request':None,'media':'application/json'})[0]==404
 state['afterRowsSha256']=snapshot();assert state['afterRowsSha256']==before
 state['originalRowsPreserved']=True;save()
print(json.dumps({'status':state['status'],'nativeSha256':n['nativeSha256'],'requests':len(state['requests']),'originalRowsPreserved':True}))
