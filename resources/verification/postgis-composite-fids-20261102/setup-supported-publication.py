"""Exercise existing registration profiles; NOT a same-payload REST parity test.

The original extensionless Native 404 and unsupported connection options remain
recorded separately. This scenario allows the actual composite workflow to proceed
while those product gaps are implemented, without overwriting that failed attempt.
"""
from pathlib import Path
import base64, hashlib, json, urllib.error, urllib.request

E = Path(__file__).resolve().parent
d = json.loads((E/'private/environment.json').read_text())
tokens = json.loads((E/'private/native/auth.json').read_text())
bases = {name: json.loads((E/(name+'-live.json')).read_text())['baseUrl'] for name in ['native','reference']}
assert all(base.startswith('http://127.0.0.1:') for base in bases.values())
assert 'tastegeo_composite_20261102' in d['compositeUrl']
records = []
progress = E/'publication-supported-progress.json'
assert not progress.exists(), 'Preserve prior attempt and resume from its first incomplete operation'

def call(product, path, method='GET', body=None):
    auth = 'Bearer '+tokens['admin'] if product == 'native' else 'Basic '+base64.b64encode(b'admin:geoserver').decode()
    request = urllib.request.Request(bases[product]+path, data=None if body is None else json.dumps(body).encode(), headers={'Authorization':auth,'Content-Type':'application/json'}, method=method)
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            status, data = response.status, response.read()
    except urllib.error.HTTPError as failure:
        status, data = failure.code, failure.read()
    assert all(token.encode() not in data for token in [tokens['admin'],tokens['reader']])
    name = f'publication-supported-{len(records):02d}-{product}.bin'
    (E/name).write_bytes(data)
    records.append({'product':product,'method':method,'path':path,'status':status,'body':name,'sha256':hashlib.sha256(data).hexdigest()})
    progress.write_text(json.dumps(records,indent=2)+'\n',encoding='utf-8',newline='\n')
    return status, data

for product in ['native','reference']:
    suffix = '.json' if product == 'native' else ''
    status,_ = call(product,'/rest/workspaces/qa.json')
    if status == 404:
        status,_ = call(product,'/rest/workspaces'+suffix,'POST',{'workspace':{'name':'qa'}})
        assert status in [200,201], (product,'workspace',status)
    else:
        assert status == 200, (product,'workspace lookup',status)
    status, body = call(product,'/rest/namespaces/qa.json')
    if status != 200 or json.loads(body)['namespace']['uri'] != 'urn:qa':
        status,_ = call(product,'/rest/namespaces/qa.json','PUT',{'namespace':{'prefix':'qa','uri':'urn:qa'}})
        assert status == 200, (product,'namespace',status)
    status,_ = call(product,'/rest/workspaces/qa/datastores/composite_pg.json')
    if status == 404:
        if product == 'native':
            document = {'dataStore':{'name':'composite_pg','type':'PostGIS','connectionParameters':{'secretReference':{'string':'POSTGIS_URL'},'schema':{'string':'composite'}}}}
        else:
            params = {'host':'127.0.0.1','port':str(d['port']),'database':'tastegeo_composite_20261102','user':'store_app','dbtype':'postgis','schema':'composite','SSL mode':'DISABLE','Expose primary keys':'true','validate connections':'true','min connections':'0','max connections':'2'}
            document = {'dataStore':{'name':'composite_pg','connectionParameters':params}}
        status,_ = call(product,'/rest/workspaces/qa/datastores'+suffix,'POST',document)
        assert status in [200,201], (product,'store',status)
    else:
        assert status == 200, (product,'store lookup',status)
    for table in ['assets','uuid_assets','numeric_assets']:
        collection = '/rest/workspaces/qa/datastores/composite_pg/featuretypes'
        status,_ = call(product,collection+'/'+table+'.json')
        if status == 404:
            status,_ = call(product,collection+suffix,'POST',{'featureType':{'name':table,'nativeName':table,'srs':'EPSG:4326','enabled':True}})
            assert status in [200,201], (product,table,status)
        else:
            assert status == 200, (product,'feature lookup',status)
    print(product+' supported-profile REST publication complete',flush=True)

(E/'publication-supported-setup.json').write_text(json.dumps({'pass':True,'restPayloadParity':False,'nativeProfile':'environment-secret-reference/legacy-exposed-keys','referenceProfile':'PostGIS-parameters/explicit-exposed-keys','extensionlessFixRuntimeVerified':False,'records':records,'operatingDataTouched':False},indent=2)+'\n',encoding='utf-8',newline='\n')
