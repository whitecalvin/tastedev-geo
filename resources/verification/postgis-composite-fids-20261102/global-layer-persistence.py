"""Owned fresh-alias persistence acceptance, with explicit process restarts between phases."""
from pathlib import Path
import hashlib,json,os,subprocess,sys,urllib.request,urllib.error,uuid
E=Path(__file__).resolve().parent;R=Path.cwd();sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest();phase=sys.argv[1]
assert phase in ['prepare','verify','verify-removed']
n=json.loads((E/'native-live.json').read_text());a=json.loads((E/'artifact.json').read_text());auth=json.loads((E/'private/native/auth.json').read_text());d=json.loads((E/'private/environment.json').read_text())
assert n['nativeSha256']==a['sha256']==sha(R/a['path'])
for name,h in a['source'].items():assert sha(R/name)==h,name
base=n['baseUrl'];assert base.startswith('http://127.0.0.1:')
record=E/('global-layer-persistence-'+a['sha256'][:8]+'.json')
state=json.loads(record.read_text()) if record.exists() else None
if phase=='prepare':
 assert state is None
 state={'status':'PREPARING','nativeSha256':a['sha256'],'alias':'persist_'+uuid.uuid4().hex[:16],'beforePid':n['pid'],'requests':[],'authSha256':sha(E/'private/native/auth.json'),'environmentSha256':sha(E/'private/environment.json'),'operatingDataTouched':False,'wholeProductComplete':False}
else:
 assert state is not None and state['nativeSha256']==a['sha256']
 assert state['authSha256']==sha(E/'private/native/auth.json') and state['environmentSha256']==sha(E/'private/environment.json')
 assert n['pid']!=(state['beforePid'] if phase=='verify' else state['afterFirstRestartPid'])
 assert state['status']==('PREPARED_RESTART_REQUIRED' if phase=='verify' else 'REMOVED_SECOND_RESTART_REQUIRED')
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))};env['PGCLIENTENCODING']='UTF8'
psql=['resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe','-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(q):return subprocess.check_output(psql,input=q.encode(),env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve();assert sql('SELECT marker FROM public.test_environment')==d['marker']
def snapshot():return hashlib.sha256(sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.assets t').encode()).hexdigest()
before='74cfb8771f91d1c4fb69035531f39d0230873647d6aa8f3ccba51c85fa14bf00';assert snapshot()==before
name=state['alias'];target='/rest/layers/qa:'+name;ft='/rest/workspaces/qa/datastores/composite_visibility_20261103/featuretypes/'+name+'.json'
def save():record.write_text(json.dumps(state,indent=2)+'\n',encoding='utf-8')
def request(method,path,body=None,extra=None):
 headers={'Authorization':'Bearer '+auth['admin'],'Content-Type':'application/json'};headers.update(extra or {})
 raw=body.encode() if isinstance(body,str) else None
 try:
  with urllib.request.urlopen(urllib.request.Request(base+path,data=raw,headers=headers,method=method),timeout=40) as r:status,result,response_headers=r.status,r.read(),dict(r.headers)
 except urllib.error.HTTPError as ex:status,result,response_headers=ex.code,ex.read(),dict(ex.headers)
 f=record.stem+'-'+str(len(state['requests']))+'.bin';(E/f).write_bytes(result)
 state['requests'].append({'phase':phase,'method':method,'path':path,'status':status,'body':f,'sha256':sha(E/f)});save();assert snapshot()==before
 return status,result,{k.lower():v for k,v in response_headers.items()}
try:
 if phase=='prepare':
  assert request('GET',ft)[0]==404
  assert request('POST',ft.rsplit('/',1)[0]+'.json',json.dumps({'featureType':{'name':name,'nativeName':'assets','srs':'EPSG:4326'}}))[0]==201
  assert request('PUT',target,'{"layer":{"queryable":false}}')[0]==200
  status,raw,h=request('GET',target+'.json');assert status==200 and json.loads(raw)['layer']['queryable'] is False
  state.update(status='PREPARED_RESTART_REQUIRED',oldCatalogVersion=h['x-tastegeo-catalog-version'],beforeRowsSha256=before)
 elif phase=='verify':
  status,raw,h=request('GET',target+'.json');assert status==200 and json.loads(raw)['layer']['queryable'] is False
  assert h['x-tastegeo-catalog-version']!=state['oldCatalogVersion']
  token={'x-tastegeo-catalog-version':state['oldCatalogVersion']}
  assert request('PUT',target,'{"layer":{"queryable":true}}',token)[0]==412
  assert request('DELETE',target,extra=token)[0]==412
  status,raw,h=request('GET',target+'.json');assert status==200 and json.loads(raw)['layer']['queryable'] is False
  assert request('DELETE',target,extra={'x-tastegeo-catalog-version':h['x-tastegeo-catalog-version']})[0]==200
  assert request('GET',ft)[0]==200
  assert request('DELETE',ft)[0]==200
  assert request('GET',target+'.json')[0]==404
  state.update(status='REMOVED_SECOND_RESTART_REQUIRED',afterFirstRestartPid=n['pid'])
 else:
  assert request('GET',target+'.json')[0]==404 and request('GET',ft)[0]==404
  state.update(status='SCOPED_PERSISTENCE_VERIFIED',afterSecondRestartPid=n['pid'],afterRowsSha256=snapshot(),originalRowsPreserved=True)
except Exception as ex:
 state.update(failedPhase=phase,failureType=type(ex).__name__,failure=str(ex));raise
finally:save()
print(json.dumps({'phase':phase,'status':state['status'],'nativeSha256':a['sha256'],'originalRowsPreserved':snapshot()==before}))
