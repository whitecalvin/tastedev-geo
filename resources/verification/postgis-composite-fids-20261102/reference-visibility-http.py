"""Observe original HTTP visibility, alias identities and schema cache replacement.

Only adds a new named catalog fixture in the owned reference copy; source tables
and original stores/layers are never changed. No connection secrets are recorded.
"""
from pathlib import Path
import base64, hashlib, json, os, shutil, subprocess, urllib.error, urllib.parse, urllib.request
import xml.etree.ElementTree as ET

R = Path.cwd()
E = Path(__file__).resolve().parent
live = json.loads((E/'reference-live.json').read_text())
base = live['baseUrl']
assert base.startswith('http://127.0.0.1:') and live['privateFixture']
d = json.loads((E/'private/environment.json').read_text())
auth = 'Basic '+base64.b64encode(b'admin:geoserver').decode()
target = E/'reference-visibility-http.json'
previous = json.loads(target.read_text()) if target.exists() else None
store = 'composite_visibility_20261103'
tables = [('assets','visibility_assets'),('uuid_assets','visibility_uuid'),('numeric_assets','visibility_numeric')]
env = {k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','GEOSERVER','TASTEGEO'))}
psql = [str(R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(text):
    return subprocess.check_output(psql+['-c',text],env=env,text=True,encoding='utf-8').strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve() == (E/'private/pgdata').resolve()
assert sql('SELECT marker FROM public.test_environment') == d['marker']
def baseline():
    return {name:hashlib.sha256(sql(f"SELECT COALESCE(jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text,'[]') FROM composite.{name} t").encode()).hexdigest() for name,_ in tables}
before = baseline()
assert before == json.loads((E/'identity-final-data-state.json').read_text())['final']
if previous:
    assert previous['baselineBefore'] == previous['baselineAfter'] == before
    assert previous['reference'] == live
    for record in previous['requests']:
        if 'body' in record:
            assert hashlib.sha256((E/record['body']).read_bytes()).hexdigest() == record['responseSha256']
    archive = E/'reference-visibility-http-before-full-parameters-resume.json'
    assert not archive.exists(), 'Inspect later resume checkpoint before continuing'
    shutil.copy2(target,archive)
requests = previous['requests'] if previous else []
cases = previous['cases'] if previous else []
def save():
    target.write_text(json.dumps({'reference':live,'sourceBinding':'reference-binding.json','ownedStore':store,'tables':tables,'requests':requests,'cases':cases,'baselineBefore':before,'baselineAfter':baseline(),'sourceTableWrites':False,'originalStoresModified':False},indent=2)+'\n',encoding='utf-8',newline='\n')
def call(method,path,document=None,raw=True):
    body = json.dumps(document).encode() if document is not None else None
    request = urllib.request.Request(base+path,data=body,method=method,headers={'Authorization':auth,**({'Content-Type':'application/json'} if body else {})})
    try:
        with urllib.request.urlopen(request,timeout=30) as response:
            status,data = response.status,response.read()
    except urllib.error.HTTPError as error:
        status,data = error.code,error.read()
    record = {'method':method,'path':path,'status':status,'responseSha256':hashlib.sha256(data).hexdigest()}
    if body:
        record['requestSha256'] = hashlib.sha256(body).hexdigest()
    if raw:
        name = f'reference-visibility-http-{len(requests):03d}.bin'
        assert not (E/name).exists()
        (E/name).write_bytes(data)
        record['body'] = name
    requests.append(record)
    save()
    return status,data
entries = [{'@key':key,'$':value} for key,value in [('dbtype','postgis'),('host','127.0.0.1'),('port',str(d['port'])),('database','tastegeo_composite_20261102'),('schema','composite'),('user','store_app')]]
if not previous:
    status,data = call('GET','/rest/about/version.json',raw=False)
    assert status == 200 and b'3.1.0-SNAPSHOT' in data
    status,_ = call('GET',f'/rest/workspaces/qa/datastores/{store}.json',raw=False)
    assert status == 404, 'Fixture name already exists; inspect before mutation'
    status,_ = call('POST','/rest/workspaces/qa/datastores.json',{'dataStore':{'name':store,'enabled':True,'connectionParameters':{'entry':entries}}})
    assert status == 201
    for native,alias in tables:
        status,_ = call('POST',f'/rest/workspaces/qa/datastores/{store}/featuretypes.json',{'featureType':{'name':alias,'nativeName':native,'srs':'EPSG:4326','enabled':True}})
        assert status == 201
for phase,exposed in [('default-hidden',False),('explicit-shown',True),('explicit-hidden',False)]:
    if sum(case['phase'] == phase for case in cases) == 9:
        continue
    if phase != 'default-hidden':
        status,_ = call('PUT',f'/rest/workspaces/qa/datastores/{store}.json',{'dataStore':{'name':store,'connectionParameters':{'entry':entries+[{'@key':'Expose primary keys','$':str(exposed).lower()}]}}})
        assert status == 200
    for native,alias in tables:
        keys = {'assets':['tenant','part'],'uuid_assets':['identity','part'],'numeric_assets':['tenant','amount']}[native]
        for version in ['1.0.0','1.1.0','2.0.0']:
            if any(case['phase']==phase and case['native']==native and case['version']==version for case in cases):
                continue
            args = {'service':'WFS','version':version,'typeNames' if version=='2.0.0' else 'typeName':'qa:'+alias}
            status,xml = call('GET','/ows?'+urllib.parse.urlencode({**args,'request':'DescribeFeatureType'}))
            assert status == 200
            fields = [node.attrib['name'] for node in ET.fromstring(xml).findall('.//{http://www.w3.org/2001/XMLSchema}sequence/{http://www.w3.org/2001/XMLSchema}element')]
            assert all((key in fields) == exposed for key in keys), (phase,native,version,fields)
            status,data = call('GET','/ows?'+urllib.parse.urlencode({**args,'request':'GetFeature','outputFormat':'application/json'}))
            assert status == 200
            features = json.loads(data)['features']
            assert len(features) == (4 if native=='assets' else 2)
            assert all(all((key in feature['properties']) == exposed for key in keys) for feature in features)
            fid = features[0]['id']
            status,data = call('GET','/ows?'+urllib.parse.urlencode({**args,'request':'GetFeature','featureID':fid,'outputFormat':'application/json'}))
            assert status == 200
            selected = json.loads(data)['features']
            assert selected == [features[0]]
            cases.append({'phase':phase,'exposed':exposed,'native':native,'alias':alias,'version':version,'fields':fields,'features':features,'fidRoundTrip':True})
            assert baseline() == before
            save()
print('Fixed reference visibility HTTP profiles:',len(cases),'all original source table hashes retained.')
