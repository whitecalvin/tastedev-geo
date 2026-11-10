"""Actual paired Unicode-key visibility, provided-FID insertion, all-version update/delete and failed-transaction preservation."""
from pathlib import Path
import base64,hashlib,json,os,re,subprocess,urllib.request,urllib.error,urllib.parse,uuid,xml.etree.ElementTree as ET
E=Path(__file__).resolve().parent;R=Path.cwd();sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
f=json.loads((E/'private/unicode-key-fixture.json').read_text());d=json.loads((E/'private/environment.json').read_text());a=json.loads((E/'artifact.json').read_text());n=json.loads((E/'native-live.json').read_text());r=json.loads((E/'reference-live.json').read_text());auth=json.loads((E/'private/native/auth.json').read_text())
assert a['sha256']==n['nativeSha256']==sha(R/a['path'])
for name,h in a['source'].items():assert sha(R/name)==h,name
for live in [n,r]:
 u=urllib.parse.urlsplit(live['baseUrl']);assert u.scheme=='http' and u.hostname=='127.0.0.1' and u.username is None and u.port>1024
prefix='unicode-key-writes-'+a['sha256'][:8];out=E/(prefix+'.json');assert not out.exists()
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))};env['PGCLIENTENCODING']='UTF8'
psql=['resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe','-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
before=f['originalAssetsSha256'];region='검증_'+uuid.uuid4().hex[:12]
state={'status':'RUNNING','nativeSha256':a['sha256'],'requests':[],'cases':[],'probeKey':{'순번':7108,'구역':region},'operatingDataTouched':False,'wholeProductComplete':False}
def sql(q):
    return subprocess.check_output(psql, input=q.encode(), env=env).decode().strip()

def original():
    return hashlib.sha256(sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.assets t').encode()).hexdigest()

def save():
    out.write_text(json.dumps(state, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')

def request(product, method, path, payload=None, private=False, media='application/json'):
    base = (n if product == 'native' else r)['baseUrl']
    headers = {'Content-Type': media}
    headers['Authorization'] = 'Bearer ' + auth['admin'] if product == 'native' else 'Basic ' + base64.b64encode(b'admin:geoserver').decode()
    body = payload.encode() if isinstance(payload, str) else (json.dumps(payload, ensure_ascii=False).encode() if payload is not None else None)
    try:
        with urllib.request.urlopen(urllib.request.Request(base + path, data=body, headers=headers, method=method), timeout=45) as res:
            status, raw = (res.status, res.read())
    except urllib.error.HTTPError as ex:
        status, raw = (ex.code, ex.read())
    record = {'product': product, 'method': method, 'path': path, 'status': status, 'requestShapeOnly': private}
    if not private:
        f = prefix + '-' + str(len(state['requests'])) + '.bin'
        (E / f).write_bytes(raw)
        record.update(body=f, sha256=sha(E / f))
    else:
        record['responseSha256'] = hashlib.sha256(raw).hexdigest()
    state['requests'].append(record)
    save()
    assert original() == before
    return (status, raw)
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve();assert sql('SELECT marker FROM public.test_environment')==d['marker'];assert original()==before
schema=f['schema'];assert re.fullmatch(r'unicode_key_[a-f0-9]{12}',schema)
assert re.fullmatch(r'검증_[a-f0-9]{12}',region)
store=f['store'];alias=f['alias'];root='/rest/workspaces/qa/datastores/';ft=root+store+'/featuretypes/'+alias+'.json';created=set();fid=alias+'.7108.'+region
predicate=f"\"순번\"=7108 AND \"구역\"='{region}'"
table=f'"{schema}".unicode_keys'
def protected_hash():return hashlib.sha256(sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM '+table+' t WHERE NOT ('+predicate+')').encode()).hexdigest()
def labels():return json.loads(sql("SELECT COALESCE(json_agg(label),'[]')::text FROM "+table+" WHERE "+predicate))
def reset(present):
 sql('DELETE FROM '+table+' WHERE '+predicate)
 if present:sql(f"INSERT INTO {table}(\"순번\",\"구역\",label) VALUES (7108,'{region}','seed')")
 assert protected_hash()==f['rowsSha256']
assert labels()==[] and protected_hash()==f['rowsSha256']
local=lambda tag:tag.rsplit('}',1)[-1]
def transaction(version,content):
 ns='http://www.opengis.net/wfs/2.0' if version=='2.0.0' else 'http://www.opengis.net/wfs'
 fns='http://www.opengis.net/fes/2.0' if version=='2.0.0' else 'http://www.opengis.net/ogc'
 return f'<wfs:Transaction xmlns:wfs="{ns}" xmlns:f="{fns}" xmlns:q="urn:qa" service="WFS" version="{version}">{content}</wfs:Transaction>'
def update(version,label):
 field='ValueReference' if version=='2.0.0' else 'Name';selection=f'<f:ResourceId rid="{fid}"/>' if version=='2.0.0' else f'<f:FeatureId fid="{fid}"/>'
 return f'<wfs:Update typeName="q:{alias}"><wfs:Property><wfs:{field}>label</wfs:{field}><wfs:Value>{label}</wfs:Value></wfs:Property><f:Filter>{selection}</f:Filter></wfs:Update>'
def insert(identifier):return f'<wfs:Insert idgen="UseExisting"><q:{alias} fid="{identifier}"><q:label>inserted</q:label></q:{alias}></wfs:Insert>'
specs=[('1.1.0','Insert',insert(fid),['inserted'])]
for version in ['1.0.0','1.1.0','2.0.0']:
 specs.append((version,'Update',update(version,'changed'),['changed']))
 selection=f'<f:ResourceId rid="{fid}"/>' if version=='2.0.0' else f'<f:FeatureId fid="{fid}"/>'
 specs.append((version,'Delete',f'<wfs:Delete typeName="q:{alias}"><f:Filter>{selection}</f:Filter></wfs:Delete>',[]))
specs.append(('1.1.0','Rollback',update('1.1.0','staged')+insert(alias+'.7.서울'),['seed']))
try:
 for product in ['reference','native']:
  reset(False)
  assert request(product,'GET',root+store+'.json',private=True)[0]==404
  if product=='reference':
   params={'dbtype':'postgis','host':'127.0.0.1','port':str(d['port']),'database':'tastegeo_composite_20261102','user':'store_app','schema':schema,'Expose primary keys':'true'}
   payload={'dataStore':{'name':store,'connectionParameters':{'entry':[{'@key':k,'$':v} for k,v in params.items()]}}}
  else:payload={'dataStore':{'name':store,'type':'PostGIS','connectionParameters':{'secretReference':{'string':'POSTGIS_URL'},'schema':{'string':schema},'exposePrimaryKeys':True}}}
  assert request(product,'POST',root.rstrip('/')+'.json',payload,private=True)[0]==201;created.add(product)
  assert request(product,'POST',root+store+'/featuretypes.json',{'featureType':{'name':alias,'nativeName':'unicode_keys','srs':'EPSG:4326'}})[0]==201
  uri='/ows?'+urllib.parse.urlencode({'SERVICE':'WFS','REQUEST':'GetFeature','VERSION':'2.0.0','TYPENAMES':'qa:'+alias,'OUTPUTFORMAT':'application/json'})
  status,raw=request(product,'GET',uri);assert status==200
  data=json.loads(raw)['features'];assert len(data)==2 and all({'순번','구역'}<=set(row['properties']) for row in data)
  state.setdefault('visibleKeys',{})[product]=[{'id':row['id'],'properties':row['properties']} for row in data];save()
  for version,operation,content,expected_labels in specs:
   reset(operation!='Insert')
   status,raw=request(product,'POST','/ows',transaction(version,content),media='application/xml')
   doc=ET.fromstring(raw);failed=any(local(e.tag) in ['Exception','ServiceException','FAILED'] for e in doc.iter());accepted=status==200 and not failed
   after=labels();assert after==expected_labels,(product,version,operation,status,after,expected_labels)
   assert accepted==(operation!='Rollback'),(product,version,operation,status,accepted)
   ids=[e.attrib['fid'] for e in doc.iter() if local(e.tag)=='FeatureId' and 'fid' in e.attrib]
   counters={local(e.tag):e.text for e in doc.iter() if local(e.tag) in ['totalInserted','totalUpdated','totalDeleted']}
   state['cases'].append({'product':product,'version':version,'operation':operation,'status':status,'accepted':accepted,'labelsAfter':after,'insertedIds':ids,'counters':counters});save();assert protected_hash()==f['rowsSha256']
  reset(False)
 reference=[v for v in state['cases'] if v['product']=='reference'];native=[v for v in state['cases'] if v['product']=='native'];assert len(reference)==len(native)==8
 for x,y in zip(reference,native):
  assert {k:v for k,v in x.items() if k!='product'}=={k:v for k,v in y.items() if k!='product'},(x,y)
 assert sorted(state['visibleKeys']['reference'],key=lambda x:x['id'])==sorted(state['visibleKeys']['native'],key=lambda x:x['id'])
 state['status']='SCOPED_VISIBLE_KEYS_CRUD_ROLLBACK_MATCH'
except Exception as ex:state.update(status='FAILED',failureType=type(ex).__name__,failure=str(ex));raise
finally:
 reset(False)
 for product in created:
  request(product,'DELETE','/rest/workspaces/qa/layers/'+alias+'.json');request(product,'DELETE',ft)
  assert request(product,'DELETE',root+store+'.json',private=True)[0] in [200,404]
  assert request(product,'GET',root+store+'.json',private=True)[0]==404
 assert protected_hash()==f['rowsSha256'] and original()==before;state['originalRowsPreserved']=True;save()
print(json.dumps({'status':state['status'],'nativeSha256':a['sha256'],'writePairs':len(state['cases'])//2,'originalRowsPreserved':True}))
