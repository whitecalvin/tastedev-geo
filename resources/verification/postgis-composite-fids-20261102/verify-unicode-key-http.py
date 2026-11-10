"""Current-source Native versus frozen reference: retained Unicode-key full/FID/schema contracts."""
from pathlib import Path
import base64,hashlib,json,os,subprocess,urllib.request,urllib.error,urllib.parse,xml.etree.ElementTree as ET
E=Path(__file__).resolve().parent;R=Path.cwd();sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
f=json.loads((E/'private/unicode-key-fixture.json').read_text());d=json.loads((E/'private/environment.json').read_text());a=json.loads((E/'artifact.json').read_text());n=json.loads((E/'native-live.json').read_text());r=json.loads((E/'reference-live.json').read_text());auth=json.loads((E/'private/native/auth.json').read_text())
assert a['sha256']==n['nativeSha256']==sha(R/a['path'])
for name,h in a['source'].items():assert sha(R/name)==h,name
for live in [n,r]:
 u=urllib.parse.urlsplit(live['baseUrl']);assert u.scheme=='http' and u.hostname=='127.0.0.1' and u.username is None and u.port>1024
prefix='unicode-key-http-'+a['sha256'][:8];out=E/(prefix+'.json');assert not out.exists()
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))};env['PGCLIENTENCODING']='UTF8'
psql=['resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe','-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
before=f['originalAssetsSha256'];state={'status':'RUNNING','nativeSha256':a['sha256'],'requests':[],'cases':[],'reusedReference':[],'operatingDataTouched':False,'wholeProductComplete':False}
def sql(q):
    return subprocess.check_output(psql, input=q.encode(), env=env).decode().strip()

def original():
    return hashlib.sha256(sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.assets t').encode()).hexdigest()

def save():
    out.write_text(json.dumps(state, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')

def request(product, method, path, payload=None, private=False):
    base = (n if product == 'native' else r)['baseUrl']
    headers = {'Content-Type': 'application/json'}
    headers['Authorization'] = 'Bearer ' + auth['admin'] if product == 'native' else 'Basic ' + base64.b64encode(b'admin:geoserver').decode()
    body = json.dumps(payload, ensure_ascii=False).encode() if payload is not None else None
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
schema=f['schema'];store=f['store'];alias=f['alias'];root='/rest/workspaces/qa/datastores/';ft=root+store+'/featuretypes/'+alias+'.json';created=set()
fixture_hash=lambda:hashlib.sha256(sql(f'SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM "{schema}".unicode_keys t').encode()).hexdigest()
assert fixture_hash()==f['rowsSha256']
baseline_path=E/('unicode-key-baseline-'+schema.removeprefix('unicode_key_')+'.json');baseline=json.loads(baseline_path.read_text())
reference_rows={}
for record in baseline['requests']:
 if record['product']=='reference' and '/ows?' in record['path']:
  assert sha(E/record['body'])==record['sha256'];version=urllib.parse.parse_qs(urllib.parse.urlsplit(record['path']).query)['VERSION'][0]
  reference_rows[version]=json.loads((E/record['body']).read_bytes())['features'];state['reusedReference'].append({'version':version,'record':baseline_path.name,'recordSha256':sha(baseline_path),'body':record['body'],'sha256':record['sha256'],'fixtureRowsSha256':f['rowsSha256']})
assert len(reference_rows)==3
normalize=lambda rows:sorted([{'id':v['id'],'geometry':v.get('geometry'),'properties':v['properties']} for v in rows],key=lambda v:v['id'])
def describe(raw):
 doc=ET.fromstring(raw);ns='{http://www.w3.org/2001/XMLSchema}'
 return [(node.attrib['name'],node.attrib.get('type','').split(':')[-1],node.attrib.get('minOccurs','1')) for seq in doc.iter(ns+'sequence') for node in list(seq) if node.tag==ns+'element']
try:
 for product in ['reference','native']:
  assert request(product,'GET',root+store+'.json',private=True)[0]==404
  if product=='reference':
   params={'dbtype':'postgis','host':'127.0.0.1','port':str(d['port']),'database':'tastegeo_composite_20261102','user':'store_app','schema':schema}
   payload={'dataStore':{'name':store,'connectionParameters':{'entry':[{'@key':k,'$':v} for k,v in params.items()]}}}
  else:payload={'dataStore':{'name':store,'type':'PostGIS','connectionParameters':{'secretReference':{'string':'POSTGIS_URL'},'schema':{'string':schema}}}}
  assert request(product,'POST',root.rstrip('/')+'.json',payload,private=True)[0]==201;created.add(product)
  assert request(product,'POST',root+store+'/featuretypes.json',{'featureType':{'name':alias,'nativeName':'unicode_keys','srs':'EPSG:4326'}})[0]==201
  for version in ['1.0.0','1.1.0','2.0.0']:
   type_parameter='TYPENAMES' if version=='2.0.0' else 'TYPENAME'
   base={'SERVICE':'WFS','VERSION':version,type_parameter:'qa:'+alias}
   if product=='native':
    uri='/ows?'+urllib.parse.urlencode(dict(base,REQUEST='GetFeature',OUTPUTFORMAT='application/json'))
    status,raw=request(product,'GET',uri);assert status==200
    values=json.loads(raw)['features'];assert normalize(values)==normalize(reference_rows[version])
    state['cases'].append({'version':version,'operation':'full','match':True});save()
   expected=normalize(reference_rows[version])[0]
   selector='RESOURCEID' if version=='2.0.0' else 'FEATUREID'
   uri='/ows?'+urllib.parse.urlencode(dict(base,REQUEST='GetFeature',OUTPUTFORMAT='application/json',**{selector:expected['id']}))
   status,raw=request(product,'GET',uri);assert status==200;values=json.loads(raw)['features'];assert normalize(values)==[expected]
   state['cases'].append({'version':version,'operation':'FID','product':product,'match':True});save()
   uri='/ows?'+urllib.parse.urlencode(dict(base,REQUEST='DescribeFeatureType'))
   status,raw=request(product,'GET',uri);assert status==200;fields=describe(raw);assert {v[0] for v in fields}=={'label','geom'},fields
   state.setdefault(product+'Schema',{})[version]=fields;save()
 for version in reference_rows:
  assert state['nativeSchema'][version]==state['referenceSchema'][version],(version,state['nativeSchema'],state['referenceSchema'])
 state['status']='SCOPED_READ_FID_SCHEMA_MATCH'
except Exception as ex:state.update(status='FAILED',failureType=type(ex).__name__,failure=str(ex));raise
finally:
 for product in created:
  request(product,'DELETE','/rest/workspaces/qa/layers/'+alias+'.json');request(product,'DELETE',ft)
  assert request(product,'DELETE',root+store+'.json',private=True)[0] in [200,404]
  assert request(product,'GET',root+store+'.json',private=True)[0]==404
 assert fixture_hash()==f['rowsSha256'] and original()==before;state['originalRowsPreserved']=True;save()
print(json.dumps({'status':state['status'],'nativeSha256':a['sha256'],'cases':len(state['cases']),'originalRowsPreserved':True}))
