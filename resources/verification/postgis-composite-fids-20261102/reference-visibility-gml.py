"""Capture GML property sequences/IDs/scalars on the fixed owned reference fixture."""
from pathlib import Path
import base64, hashlib, json, os, subprocess, urllib.error, urllib.parse, urllib.request
import xml.etree.ElementTree as ET

R = Path.cwd()
E = Path(__file__).resolve().parent
parent = E/'reference-visibility-http.json'
reference = json.loads(parent.read_text())
assert len(reference['cases']) == 27
live = json.loads((E/'reference-live.json').read_text())
assert live == reference['reference'] and live['baseUrl'].startswith('http://127.0.0.1:')
store = reference['ownedStore']
assert store == 'composite_visibility_20261103'
d = json.loads((E/'private/environment.json').read_text())
env = {k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','GEOSERVER','TASTEGEO'))}
psql = [str(R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(text):
    return subprocess.check_output(psql+['-c',text],env=env,text=True,encoding='utf-8').strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve() == (E/'private/pgdata').resolve()
assert sql('SELECT marker FROM public.test_environment') == d['marker']
def baseline():
    return {name:hashlib.sha256(sql(f"SELECT COALESCE(jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text,'[]') FROM composite.{name} t").encode()).hexdigest() for name,_ in reference['tables']}
assert baseline() == reference['baselineBefore'] == reference['baselineAfter']
target = E/'reference-visibility-gml.json'
assert not target.exists(), 'Inspect saved requests/cases before resuming a failed run'
requests, cases = [], []
def save():
    target.write_text(json.dumps({'reference':live,'parent':parent.name,'parentSha256':hashlib.sha256(parent.read_bytes()).hexdigest(),'cases':cases,'requests':requests,'baselineAfter':baseline(),'scope':'GML business property order, full FIDs and scalar values; geometry bytes preserved, geometry wire equivalence not asserted'},indent=2)+'\n',encoding='utf-8',newline='\n')
def call(method,path,body=None):
    data = json.dumps(body).encode() if body is not None else None
    request = urllib.request.Request(live['baseUrl']+path,data=data,method=method,headers={'Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode(),**({'Content-Type':'application/json'} if data else {})})
    try:
        with urllib.request.urlopen(request,timeout=30) as response:
            status,data = response.status,response.read()
    except urllib.error.HTTPError as error:
        status,data = error.code,error.read()
    name = f'reference-visibility-gml-{len(requests):03d}.bin'
    assert not (E/name).exists()
    (E/name).write_bytes(data)
    requests.append({'method':method,'path':path,'status':status,'body':name,'sha256':hashlib.sha256(data).hexdigest()})
    save()
    return status,data
entries = [{'@key':key,'$':value} for key,value in [('dbtype','postgis'),('host','127.0.0.1'),('port',str(d['port'])),('database','tastegeo_composite_20261102'),('schema','composite'),('user','store_app')]]
for phase,exposed in [('default-hidden',False),('explicit-shown',True),('explicit-hidden',False)]:
    # Full retained map is required by the original REST replacement contract.
    status,_ = call('PUT',f'/rest/workspaces/qa/datastores/{store}.json',{'dataStore':{'name':store,'connectionParameters':{'entry':entries+[{'@key':'Expose primary keys','$':str(exposed).lower()}]}}})
    assert status == 200
    for expected in [case for case in reference['cases'] if case['phase']==phase]:
        version,alias = expected['version'],expected['alias']
        args = {'service':'WFS','version':version,'request':'GetFeature','typeNames' if version=='2.0.0' else 'typeName':'qa:'+alias}
        status,data = call('GET','/ows?'+urllib.parse.urlencode(args))
        assert status == 200
        root = ET.fromstring(data)
        features = []
        for feature in root.iter('{urn:qa}'+alias):
            identifier = feature.attrib.get('fid') or next((value for key,value in feature.attrib.items() if key.endswith('}id')),None)
            properties = [node for node in feature if node.tag.startswith('{urn:qa}')]
            order = [node.tag.split('}')[-1] for node in properties]
            assert order == expected['fields'], (phase,alias,version,order,expected['fields'])
            scalars = {node.tag.split('}')[-1]:node.text or '' for node in properties if node.tag != '{urn:qa}geom'}
            features.append({'id':identifier,'order':order,'scalars':scalars})
        assert sorted(f['id'] for f in features) == sorted(f['id'] for f in expected['features'])
        cases.append({'phase':phase,'native':expected['native'],'alias':alias,'version':version,'features':sorted(features,key=lambda f:f['id'])})
        assert baseline() == reference['baselineBefore']
        save()
print('Fixed reference GML27 sequences, complete IDs and scalar values captured; original rows unchanged.')
