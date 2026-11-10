"""Observe Unicode PK-column registration on a separate owned schema, not the existing composite schema."""
from pathlib import Path
import base64,hashlib,json,os,subprocess,time,urllib.request,urllib.error,urllib.parse,uuid
E=Path(__file__).resolve().parent;R=Path.cwd();sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
d=json.loads((E/'private/environment.json').read_text());n=json.loads((E/'native-live.json').read_text());r=json.loads((E/'reference-live.json').read_text());auth=json.loads((E/'private/native/auth.json').read_text())
fixture_path=E/'private/unicode-key-fixture.json';assert not fixture_path.exists(), 'Reuse the recorded fixture instead of creating another schema'
tag=uuid.uuid4().hex[:12];schema='unicode_key_'+tag;store='unicode_store_'+tag;alias='unicode_keys_'+tag
prefix='unicode-key-baseline-'+tag;out=E/(prefix+'.json');assert not out.exists()
for live in [n,r]:assert live['baseUrl'].startswith('http://127.0.0.1:')
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))};env['PGCLIENTENCODING']='UTF8'
psql=['resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe','-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(q):return subprocess.check_output(psql,input=q.encode(),env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve();assert sql('SELECT marker FROM public.test_environment')==d['marker']
def original():return hashlib.sha256(sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.assets t').encode()).hexdigest()
before=original();assert before=='74cfb8771f91d1c4fb69035531f39d0230873647d6aa8f3ccba51c85fa14bf00'
assert sql("SELECT count(*) FROM pg_namespace WHERE nspname='"+schema+"'")=='0'
fixture={'schema':schema,'table':'unicode_keys','store':store,'alias':alias,'marker':d['marker'],'owner':'life_owner','runtimeRole':'store_app','createdBy':'probe-unicode-key-columns.py','createdAt':time.time(),'keyOrder':['순번','구역'],'originalAssetsSha256':before,'retainedForNativeImplementation':True}
fixture_path.write_text(json.dumps(fixture,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
sql(f"""CREATE SCHEMA "{schema}" AUTHORIZATION life_owner; CREATE TABLE "{schema}".unicode_keys ("구역" text NOT NULL,"순번" bigint NOT NULL,label text,geom geometry(Point,4326),PRIMARY KEY ("순번","구역")); INSERT INTO "{schema}".unicode_keys VALUES ('서울',7,'seoul',ST_SetSRID(ST_MakePoint(127,37),4326)),('부산',8,'busan',ST_SetSRID(ST_MakePoint(129,35),4326)); GRANT USAGE ON SCHEMA "{schema}" TO store_app; GRANT SELECT,INSERT,UPDATE,DELETE ON "{schema}".unicode_keys TO store_app;""")
fixture['rowsSha256']=hashlib.sha256(sql(f'SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM "{schema}".unicode_keys t').encode()).hexdigest();fixture_path.write_text(json.dumps(fixture,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
state={'status':'RUNNING','nativeSha256':n['nativeSha256'],'reference':r,'fixture':{k:v for k,v in fixture.items() if k!='marker'},'requests':[],'beforeRowsSha256':before,'operatingDataTouched':False,'wholeProductComplete':False}
def save():out.write_text(json.dumps(state,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
def request(product,method,path,payload=None,private=False):
 base=(n if product=='native' else r)['baseUrl'];headers={'Content-Type':'application/json'}
 headers['Authorization']='Bearer '+auth['admin'] if product=='native' else 'Basic '+base64.b64encode(b'admin:geoserver').decode()
 body=json.dumps(payload,ensure_ascii=False).encode() if payload is not None else None
 try:
  with urllib.request.urlopen(urllib.request.Request(base+path,data=body,headers=headers,method=method),timeout=45) as res:status,raw=res.status,res.read()
 except urllib.error.HTTPError as ex:status,raw=ex.code,ex.read()
 record={'product':product,'method':method,'path':path,'status':status,'requestShapeOnly':private}
 if not private:
  f=prefix+'-'+str(len(state['requests']))+'.bin';(E/f).write_bytes(raw);record.update(body=f,sha256=sha(E/f))
 else:record['responseSha256']=hashlib.sha256(raw).hexdigest()
 state['requests'].append(record);save();assert original()==before
 return status,raw
root='/rest/workspaces/qa/datastores/';ft=root+store+'/featuretypes/'+alias+'.json';created=set()
try:
 for product in ['reference','native']:
  assert request(product,'GET',root+store+'.json',private=True)[0]==404
  if product=='reference':
   params={'dbtype':'postgis','host':'127.0.0.1','port':str(d['port']),'database':'tastegeo_composite_20261102','user':'store_app','schema':schema}
   payload={'dataStore':{'name':store,'connectionParameters':{'entry':[{'@key':k,'$':v} for k,v in params.items()]}}}
  else:payload={'dataStore':{'name':store,'type':'PostGIS','connectionParameters':{'secretReference':{'string':'POSTGIS_URL'},'schema':{'string':schema}}}}
  status,_=request(product,'POST',root.rstrip('/')+'.json',payload,private=True)
  if status==201:
   created.add(product)
   status,_=request(product,'POST',root+store+'/featuretypes.json',{'featureType':{'name':alias,'nativeName':'unicode_keys','srs':'EPSG:4326'}})
  state[product+'PublicationStatus']=status;save()
  if product=='reference':assert status==201
  if status==201:
   for version in ['1.0.0','1.1.0','2.0.0']:
    key='TYPENAMES' if version=='2.0.0' else 'TYPENAME'
    query=urllib.parse.urlencode({'SERVICE':'WFS','REQUEST':'GetFeature','VERSION':version,key:'qa:'+alias,'OUTPUTFORMAT':'application/json'})
    status,raw=request(product,'GET','/ows?'+query);assert status==200
    data=json.loads(raw);assert len(data['features'])==2
    state.setdefault(product+'Ids',{})[version]=[x['id'] for x in data['features']];save()
 state['status']='OBSERVED'
except Exception as ex:state.update(status='FAILED',failureType=type(ex).__name__,failure=str(ex));raise
finally:
 for product in created:
  request(product,'DELETE','/rest/workspaces/qa/layers/'+alias+'.json')
  request(product,'DELETE',ft)
  assert request(product,'DELETE',root+store+'.json',private=True)[0] in [200,404]
  assert request(product,'GET',root+store+'.json',private=True)[0]==404
 state['afterRowsSha256']=original();assert state['afterRowsSha256']==before;state['originalRowsPreserved']=True;state['fixtureRetainedForImplementation']=True;save()
print(json.dumps({'status':state['status'],'nativePublicationStatus':state.get('nativePublicationStatus'),'referencePublicationStatus':state.get('referencePublicationStatus'),'evidence':str(out),'originalRowsPreserved':True}))
