from pathlib import Path
import base64, hashlib, json, time, urllib.error, urllib.request

R = Path.cwd()
E = Path(__file__).resolve().parent
d = json.loads((E/'private/environment.json').read_text())
native = json.loads((E/'native-live.json').read_text())['baseUrl']
tokens = json.loads((E/'private/native/auth.json').read_text())
end = time.monotonic()+240
while not (E/'reference-live.json').exists():
    assert time.monotonic()<end,'Reference readiness deadline'
    time.sleep(.2)
reference = json.loads((E/'reference-live.json').read_text())['baseUrl']
assert native.startswith('http://127.0.0.1:') and reference.startswith('http://127.0.0.1:')
records = []
def call(product, path, method='GET', body=None):
    base, auth = (native, 'Bearer '+tokens['admin']) if product == 'native' else (reference, 'Basic '+base64.b64encode(b'admin:geoserver').decode())
    request = urllib.request.Request(base+path,data=None if body is None else json.dumps(body).encode(),headers={'Authorization':auth,'Content-Type':'application/json'},method=method)
    try:
        with urllib.request.urlopen(request,timeout=60) as response: status, data = response.status,response.read()
    except urllib.error.HTTPError as failure: status,data=failure.code,failure.read()
    assert tokens['admin'].encode() not in data and tokens['reader'].encode() not in data
    name = f'publication-{len(records):02d}-{product}.bin'
    (E/name).write_bytes(data)
    records.append({'product':product,'path':path,'method':method,'status':status,'body':name,'sha256':hashlib.sha256(data).hexdigest()})
    (E/'publication-progress.json').write_text(json.dumps(records,indent=2)+'\n',encoding='utf-8',newline='\n')
    return status,data

for product in ['native','reference']:
    status,_=call(product,'/rest/workspaces/qa.json')
    if status==404:
        status,_=call(product,'/rest/workspaces','POST',{'workspace':{'name':'qa'}})
        assert status in [200,201],(product,'workspace',status)
    else: assert status==200,(product,'workspace lookup',status)
    status,_=call(product,'/rest/namespaces/qa.json','PUT',{'namespace':{'prefix':'qa','uri':'urn:qa'}})
    assert status==200,(product,'namespace',status)
    params={'host':'127.0.0.1','port':str(d['port']),'database':'tastegeo_composite_20261102','user':'store_app','dbtype':'postgis','schema':'composite','SSL mode':'DISABLE','Expose primary keys':'true','validate connections':'true','min connections':'0','max connections':'2'}
    status,_=call(product,'/rest/workspaces/qa/datastores/composite_pg.json')
    if status==404:
        status,_=call(product,'/rest/workspaces/qa/datastores','POST',{'dataStore':{'name':'composite_pg','connectionParameters':params}})
        assert status in [200,201],(product,'store',status)
    else: assert status==200,(product,'owned store lookup',status)
    for table in ['assets','uuid_assets','numeric_assets']:
        path='/rest/workspaces/qa/datastores/composite_pg/featuretypes/'+table+'.json'
        status,_=call(product,path)
        if status==404:
            status,data=call(product,'/rest/workspaces/qa/datastores/composite_pg/featuretypes','POST',{'featureType':{'name':table,'nativeName':table,'srs':'EPSG:4326','enabled':True}})
            assert status in [200,201],(product,table,status,data[:300])
        else: assert status==200,(product,'owned feature lookup',status)
    print(product+' actual REST composite store and three layers published',flush=True)
(E/'publication-setup.json').write_text(json.dumps({'pass':True,'records':records,'operatingDataTouched':False,'sampleSourcePreserved':True},indent=2)+'\n',encoding='utf-8',newline='\n')
