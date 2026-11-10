"""Global REST contract on a fresh alias only; leave source rows untouched."""
from pathlib import Path
import base64,hashlib,json,os,subprocess,urllib.request,urllib.error,uuid
E=Path(__file__).resolve().parent
live=json.loads((E/'reference-live.json').read_text());d=json.loads((E/'private/environment.json').read_text())
base=live['baseUrl'];assert base.startswith('http://127.0.0.1:') and base.endswith('/geoserver')
name='global_'+uuid.uuid4().hex[:16];prefix='global-layer-reference-recursive-'+name
out=E/(prefix+'.json');assert not out.exists()
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))};env['PGCLIENTENCODING']='UTF8'
psql=['resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe','-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(q):return subprocess.check_output(psql,input=q.encode(),env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve()
assert sql('SELECT marker FROM public.test_environment')==d['marker']
def snapshot():return hashlib.sha256(sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.assets t').encode()).hexdigest()
before=snapshot();assert before=='74cfb8771f91d1c4fb69035531f39d0230873647d6aa8f3ccba51c85fa14bf00'
state={'status':'RUNNING','reference':live,'alias':name,'beforeRowsSha256':before,'requests':[],'scope':'Fresh owned reference alias only; no existing layer or physical row mutations'}
def save():out.write_text(json.dumps(state,indent=2)+'\n',encoding='utf-8')
def request(method,path,body=None,media='application/json'):
 raw=body.encode() if isinstance(body,str) else None
 headers={'Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode(),'Content-Type':media}
 try:
  with urllib.request.urlopen(urllib.request.Request(base+path,data=raw,headers=headers,method=method),timeout=35) as r:status,result=r.status,r.read()
 except urllib.error.HTTPError as ex:status,result=ex.code,ex.read()
 f=prefix+'-'+str(len(state['requests']))+'.bin';(E/f).write_bytes(result)
 state['requests'].append({'method':method,'path':path,'request':body,'media':media,'status':status,'body':f,'sha256':hashlib.sha256(result).hexdigest()});save()
 assert snapshot()==before
 return status,result
ft='/rest/workspaces/qa/datastores/composite_visibility_20261103/featuretypes/'+name+'.json'
global_path='/rest/layers/qa:'+name
created=False
try:
 assert request('GET',ft)[0]==404
 body=json.dumps({'featureType':{'name':name,'nativeName':'assets','srs':'EPSG:4326'}})
 assert request('POST',ft.rsplit('/',1)[0]+'.json',body)[0]==201;created=True
 assert request('PUT',global_path+'.json','{"layer":{"queryable":false}}')[0]==200
 status,raw=request('GET',global_path+'.json');assert status==200 and json.loads(raw)['layer']['queryable'] is False
 assert request('PUT','/rest/layers/'+name+'.xml','<layer><queryable>true</queryable></layer>','application/xml')[0]==200
 status,raw=request('GET',global_path+'.json');assert status==200 and json.loads(raw)['layer']['queryable'] is True
 assert request('DELETE',global_path+'.json?recurse=true')[0]==200
 assert request('GET',global_path+'.json')[0]==404
 assert request('GET',ft)[0]==404
 state['status']='SCOPED_REFERENCE_OBSERVED'
except Exception as ex:
 state.update(status='FAILED',failureType=type(ex).__name__,failure=str(ex));raise
finally:
 if created:
  request('DELETE','/rest/workspaces/qa/layers/'+name+'.json')
  assert request('DELETE',ft)[0] in [200,404]
  assert request('GET',ft)[0]==404
 state['afterRowsSha256']=snapshot();assert state['afterRowsSha256']==before
 state['originalRowsPreserved']=True;save()
print(json.dumps({'status':state['status'],'evidence':str(out),'requests':len(state['requests']),'originalRowsPreserved':True}))
