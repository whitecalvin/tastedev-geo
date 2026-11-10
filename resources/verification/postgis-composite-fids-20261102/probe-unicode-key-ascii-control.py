from pathlib import Path
import base64,hashlib,json,os,subprocess,urllib.request,urllib.error,urllib.parse,xml.etree.ElementTree as ET
E=Path(__file__).resolve().parent;sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
f=json.loads((E/'private/unicode-key-fixture.json').read_text());d=json.loads((E/'private/environment.json').read_text());n=json.loads((E/'native-live.json').read_text());r=json.loads((E/'reference-live.json').read_text());auth=json.loads((E/'private/native/auth.json').read_text())
assert n['baseUrl'].startswith('http://127.0.0.1:')
prefix='unicode-key-ascii-control-'+n['nativeSha256'][:8];out=E/(prefix+'.json');assert not out.exists()
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))};env['PGCLIENTENCODING']='UTF8'
psql=['resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe','-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
before=f['originalAssetsSha256'];state={'status':'RUNNING','nativeSha256':n['nativeSha256'],'requests':[],'cases':[],'fixedReferenceOriginal':'unicode-key-baseline-'+f['schema'].removeprefix('unicode_key_')+'.json','scope':'Observe Native TYPENAMES alias and actual new-source schema access; original reference used legacy TYPENAME, not identical wire','operatingDataTouched':False,'wholeProductComplete':False}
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
schema=f['schema'];store=f['store'];alias='ascii_keys_'+f['schema'].removeprefix('unicode_key_');root='/rest/workspaces/qa/datastores/';ft=root+store+'/featuretypes/'+alias+'.json';created=False
assert hashlib.sha256(sql(f'SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM "{schema}".unicode_keys t').encode()).hexdigest()==f['rowsSha256']
assert sql("SELECT count(*) FROM pg_tables WHERE schemaname='"+schema+"' AND tablename='ascii_keys'")=="0"
sql(f"CREATE TABLE \"{schema}\".ascii_keys (region text NOT NULL,seq bigint NOT NULL,label text,geom geometry(Point,4326),PRIMARY KEY(seq,region)); INSERT INTO \"{schema}\".ascii_keys VALUES ('north',7,'ascii-north',ST_SetSRID(ST_MakePoint(127,37),4326)),('south',8,'ascii-south',ST_SetSRID(ST_MakePoint(129,35),4326)); GRANT SELECT,INSERT,UPDATE,DELETE ON \"{schema}\".ascii_keys TO store_app;")
try:
 assert request('native','GET',root+store+'.json',private=True)[0]==404
 payload={'dataStore':{'name':store,'type':'PostGIS','connectionParameters':{'secretReference':{'string':'POSTGIS_URL'},'schema':{'string':schema}}}}
 assert request('native','POST',root.rstrip('/')+'.json',payload,private=True)[0]==201;created=True
 assert request('native','POST',root+store+'/featuretypes.json',{'featureType':{'name':alias,'nativeName':'ascii_keys','srs':'EPSG:4326'}})[0]==201
 for version in ['1.0.0','1.1.0','2.0.0']:
  query=urllib.parse.urlencode({'SERVICE':'WFS','REQUEST':'GetFeature','VERSION':version,'TYPENAMES':'qa:'+alias,'OUTPUTFORMAT':'application/json'})
  status,raw=request('native','GET','/ows?'+query)
  row={'version':version,'status':status}
  try:
   data=json.loads(raw);row.update(features=len(data.get('features',[])),ids=[v['id'] for v in data.get('features',[])])
  except (ValueError,KeyError):
   doc=ET.fromstring(raw);row['exceptions']=[{'code':e.attrib.get('code',e.attrib.get('exceptionCode')),'locator':e.attrib.get('locator'),'message':(e.text or '')[:220]} for e in doc.iter() if e.tag.rsplit('}',1)[-1] in ['Exception','ServiceException','ExceptionText']]
  state['cases'].append(row);save()
 state['status']='OBSERVED'
finally:
 if created:
  request('native','DELETE','/rest/workspaces/qa/layers/'+alias+'.json');request('native','DELETE',ft)
  assert request('native','DELETE',root+store+'.json',private=True)[0] in [200,404]
  assert request('native','GET',root+store+'.json',private=True)[0]==404
 assert original()==before;state['originalRowsPreserved']=True;save()
print(json.dumps({'status':state['status'],'cases':state['cases'],'originalRowsPreserved':True}))
