"""Qualify new Native catalog visibility against preserved original HTTP cases.

Resumes successful steps by checked hashes; only the named owned fixture is
created/updated. No source-table write or original-store update is performed.
"""
from pathlib import Path
import hashlib, json, os, subprocess, sys, urllib.error, urllib.parse, urllib.request
import xml.etree.ElementTree as ET

R = Path.cwd()
E = Path(__file__).resolve().parent
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
artifact = json.loads((E/'artifact.json').read_text())
live = json.loads((E/'native-live.json').read_text())
assert live['nativeSha256'] == artifact['sha256'] == sha(R/artifact['path'])
assert all((R/name).is_file() and sha(R/name)==digest for name,digest in artifact['source'].items()), 'Capture the source-qualified candidate before running changed-path comparisons'
source = 'crates/tastegeo-datastore-api/src/route_visibility.rs'
assert artifact['source'].get(source) == sha(R/source), 'Do not run against pre-visibility Native'
assert live['baseUrl'].startswith('http://127.0.0.1:') and live['ownedOnly']
reference_path = E/'reference-visibility-http.json'
reference = json.loads(reference_path.read_text())
assert len(reference['cases']) == 27
for record in reference['requests']:
    if 'body' in record:
        assert sha(E/record['body']) == record['responseSha256']
gml_path = E/'reference-visibility-gml.json'
gml_reference = json.loads(gml_path.read_text())
assert len(gml_reference['cases']) == 27 and gml_reference['parentSha256'] == sha(reference_path)
for record in gml_reference['requests']:
    assert sha(E/record['body']) == record['sha256']
auth = json.loads((E/'private/native/auth.json').read_text())
database = json.loads((E/'private/environment.json').read_text())
env = {k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','GEOSERVER','TASTEGEO'))}
psql = [str(R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(database['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(text):
    return subprocess.check_output(psql+['-c',text],env=env,text=True,encoding='utf-8').strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve() == (E/'private/pgdata').resolve()
assert sql('SELECT marker FROM public.test_environment') == database['marker']
def baseline():
    return {name:hashlib.sha256(sql(f"SELECT COALESCE(jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text,'[]') FROM composite.{name} t").encode()).hexdigest() for name,_ in reference['tables']}
before = baseline()
assert before == reference['baselineBefore'] == reference['baselineAfter']
prefix = 'visibility-native-'+artifact['sha256'][:8]
target = E/(prefix+'.json')
state = json.loads(target.read_text()) if target.exists() else {
    'status':'RUNNING','native':artifact['sha256'],'reference':reference_path.name,
    'referenceSha256':sha(reference_path),'referenceGmlSha256':sha(gml_path),'baselineBefore':before,'created':False,
    'published':[],'phase':None,'requests':[],'cases':[],'checks':[],
}
if not target.exists() and '--reuse-setup-from' in sys.argv:
    name = sys.argv[sys.argv.index('--reuse-setup-from')+1]
    previous_path = E/name
    assert previous_path.resolve().parent == E.resolve()
    previous = json.loads(previous_path.read_text())
    proof_path = E/'visibility-setup-proof-14d6cf92.json'
    proof = json.loads(proof_path.read_text())
    assert proof['journal'] == name and proof['journalSha256'] == sha(previous_path)
    assert previous['referenceSha256'] == state['referenceSha256']
    assert previous['baselineAfter'] == before and previous['created'] and not previous['cases']
    old_artifact = json.loads((E/f'artifact-{previous["native"]}.json').read_text())
    assert sha(R/old_artifact['path']) == previous['native']
    changed = [name for name,digest in old_artifact['source'].items() if artifact['source'].get(name) != digest]
    assert changed == ['crates/tastegeo-wfs/src/lib.rs'], changed
    reuse = json.loads((E/'order-source-reuse.json').read_text())
    assert reuse['beforeNative'] == previous['native'] and reuse['afterSha256'] == artifact['source'][changed[0]]
    catalog = json.loads((E/'private/native/runtime.json').read_text())['catalog']
    assert hashlib.sha256(json.dumps(catalog,sort_keys=True,separators=(',',':')).encode()).hexdigest() == proof['catalogSha256']
    state.update(created=True,published=previous['published'],phase=None,setupReusedFrom={'journal':name,'sha256':sha(previous_path),'proof':proof_path.name,'sourceReuseProof':'order-source-reuse.json','scope':'Only successful store/type creation reused; all XML/feature comparisons run on this candidate'})
assert state['native'] == artifact['sha256'] and state['referenceSha256'] == sha(reference_path)
assert state['referenceGmlSha256'] == sha(gml_path)
assert state['baselineBefore'] == before
for record in state['requests']:
    assert sha(E/record['body']) == record['responseSha256']
store = reference['ownedStore']
assert store == 'composite_visibility_20261103'
def save():
    state['baselineAfter'] = baseline()
    target.write_text(json.dumps(state,indent=2)+'\n',encoding='utf-8',newline='\n')
def call(method,path,document=None,role='admin',xml=False):
    body = document.encode() if xml else json.dumps(document).encode() if document is not None else None
    headers = {'Content-Type':'application/xml' if xml else 'application/json'} if body else {}
    if role:
        headers['Authorization'] = 'Bearer '+auth[role]
    request = urllib.request.Request(live['baseUrl']+path,data=body,method=method,headers=headers)
    try:
        with urllib.request.urlopen(request,timeout=30) as response:
            status,data = response.status,response.read()
    except urllib.error.HTTPError as error:
        status,data = error.code,error.read()
    assert all(auth[key].encode() not in data for key in ['admin','reader'])
    name = f'{prefix}-{len(state["requests"]):03d}.bin'
    assert not (E/name).exists()
    (E/name).write_bytes(data)
    state['requests'].append({'method':method,'path':path,'role':role or 'anonymous','status':status,'request':document,'body':name,'responseSha256':sha(E/name)})
    save()
    return status,data
def normalized(features):
    return sorted([{'id':f['id'],'geometry':f['geometry'],'properties':f['properties']} for f in features],key=lambda f:f['id'])
def query_args(version,alias):
    return {'service':'WFS','version':version,'typeNames' if version=='2.0.0' else 'typeName':'qa:'+alias}
store_path = f'/rest/workspaces/qa/datastores/{store}.json'
document = {'dataStore':{'name':store,'type':'PostGIS','connectionParameters':{'secretReference':{'string':'POSTGIS_URL'},'schema':{'string':'composite'}}}}
if not state['created']:
    succeeded = any(r['method']=='POST' and r['path']=='/rest/workspaces/qa/datastores.json' and r['status']==201 for r in state['requests'])
    if not succeeded:
        status,_ = call('GET',store_path)
        assert status == 404, 'Fixture name exists without our creation receipt'
        for role in [None,'reader']:
            status,_ = call('POST','/rest/workspaces/qa/datastores.json',document,role)
            assert status in [401,403] and baseline() == before
        status,_ = call('POST','/rest/workspaces/qa/datastores.json',document)
        assert status == 201
    state['created'] = True
    save()
status,data = call('GET',store_path)
assert status == 200
assert json.loads(data)['dataStore']['connectionParameters']['redacted'] is True
assert b'secretReference' not in data and database['compositeUrl'].encode() not in data
for native,alias in reference['tables']:
    if alias in state['published']:
        continue
    path = f'/rest/workspaces/qa/datastores/{store}/featuretypes.json'
    body = {'featureType':{'name':alias,'nativeName':native,'srs':'EPSG:4326'}}
    succeeded = any(r['method']=='POST' and r['path']==path and r['request']==body and r['status']==201 for r in state['requests'])
    if not succeeded:
        status,_ = call('POST',path,body)
        assert status == 201
    state['published'].append(alias)
    save()
for phase,exposed in [('default-hidden',False),('explicit-shown',True),('explicit-hidden',False)]:
    if sum(case['phase']==phase for case in state['cases']) == 9:
        continue
    if state['phase'] != phase:
        if phase == 'explicit-shown':
            status,data = call('GET',store_path)
            assert status == 200
            update = json.loads(data)
            update['dataStore']['connectionParameters']['exposePrimaryKeys'] = True
            status,_ = call('PUT',store_path,update)
            assert status == 200
        elif phase == 'explicit-hidden':
            status,_ = call('PUT',store_path.removesuffix('.json')+'.xml',f'<dataStore><name>{store}</name><type>PostGIS</type><connectionParameters><exposePrimaryKeys>false</exposePrimaryKeys></connectionParameters></dataStore>',xml=True)
            assert status == 200
        state['phase'] = phase
        save()
    status,data = call('GET',store_path)
    assert status == 200 and json.loads(data)['dataStore']['connectionParameters']['exposePrimaryKeys'] is exposed
    for expected in [case for case in reference['cases'] if case['phase']==phase]:
        if any(case['phase']==phase and case['native']==expected['native'] and case['version']==expected['version'] for case in state['cases']):
            continue
        args = query_args(expected['version'],expected['alias'])
        status,data = call('GET','/ows?'+urllib.parse.urlencode({**args,'request':'DescribeFeatureType'}))
        assert status == 200
        fields = [node.attrib['name'] for node in ET.fromstring(data).findall('.//{http://www.w3.org/2001/XMLSchema}sequence/{http://www.w3.org/2001/XMLSchema}element')]
        assert fields == expected['fields'], (phase,expected['native'],expected['version'],fields,expected['fields'])
        status,data = call('GET','/ows?'+urllib.parse.urlencode({**args,'request':'GetFeature','outputFormat':'application/json'}))
        assert status == 200
        features = json.loads(data)['features']
        assert normalized(features) == normalized(expected['features']), (phase,expected['native'],expected['version'])
        for feature in expected['features']:
            status,data = call('GET','/ows?'+urllib.parse.urlencode({**args,'request':'GetFeature','featureID':feature['id'],'outputFormat':'application/json'}))
            assert status == 200 and normalized(json.loads(data)['features']) == normalized([feature])
        status,data = call('GET','/ows?'+urllib.parse.urlencode({**args,'request':'GetFeature'}))
        assert status == 200
        expected_gml = next(case for case in gml_reference['cases'] if case['phase']==phase and case['native']==expected['native'] and case['version']==expected['version'])
        actual_gml = []
        for feature in ET.fromstring(data).iter('{urn:qa}'+expected['alias']):
            identifier = feature.attrib.get('fid') or next((value for key,value in feature.attrib.items() if key.endswith('}id')),None)
            properties = [node for node in feature if node.tag.startswith('{urn:qa}')]
            actual_gml.append({'id':identifier,'order':[node.tag.split('}')[-1] for node in properties],'scalars':{node.tag.split('}')[-1]:node.text or '' for node in properties if node.tag!='{urn:qa}geom'}})
        assert sorted(actual_gml,key=lambda f:f['id']) == expected_gml['features'], (phase,expected['native'],expected['version'],'GML identity/order/scalar mismatch')
        state['cases'].append({'phase':phase,'native':expected['native'],'alias':expected['alias'],'version':expected['version'],'exposed':exposed,'schemaFieldOrderMatches':True,'idsPropertiesGeometryMatch':True,'everyReturnedFidRoundTrips':True,'gmlIdsPropertyOrderScalarsMatch':True})
        assert baseline() == before
        save()
for role in [None,'reader']:
    label = (role or 'anonymous')+'-visibility-write-denied'
    if label in state['checks']:
        continue
    status,_ = call('PUT',store_path,{'dataStore':{'name':store,'connectionParameters':{'exposePrimaryKeys':True}}},role)
    assert status in [401,403]
    state['checks'].append(label)
    save()
status,data = call('GET',store_path)
assert status == 200 and json.loads(data)['dataStore']['connectionParameters']['exposePrimaryKeys'] is False
assert baseline() == before
state['status'] = 'SCOPED_VISIBILITY_HTTP_VERIFIED'
state['originalStoresModified'] = False
state['sourceTableWrites'] = False
state['scope'] = 'WFS schema field order, full IDs, all JSON properties/geometry and GML property sequence/scalars across visibility modes; not all WFS metadata/GML geometry wire or Admin editing acceptance'
save()
print('Current Native visibility matches original27 HTTP profiles; every returned FID resolves exactly and original rows remain unchanged.')
