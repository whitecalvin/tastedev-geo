"""Owned-only literal FID fixture and resumable fixed-reference comparisons."""
from pathlib import Path
import base64, hashlib, json, os, subprocess, sys, urllib.error, urllib.parse, urllib.request
from xml.sax.saxutils import quoteattr

R=Path.cwd(); E=Path(__file__).resolve().parent
d=json.loads((E/'private/environment.json').read_text())
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','GEOSERVER','TASTEGEO'))}
psql=[str(R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(q): return subprocess.check_output(psql,input=q.encode('utf-8'),env={**env,'PGCLIENTENCODING':'UTF8'}).decode('utf-8').strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve()
assert sql('SELECT marker FROM public.test_environment')==d['marker']
def baseline():
    return {t:hashlib.sha256(sql(f"SELECT COALESCE(jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text,'[]') FROM composite.{t} t").encode()).hexdigest() for t in ['assets','uuid_assets','numeric_assets']}
before=baseline();assert before==json.loads((E/'identity-final-data-state.json').read_text())['final']
components=['north east','서울','é',' leading ','a,b','a/b','a?b','a#b','a&b',"a'b",'a"b','a:b','']
marker=E/'literal-fixture.json'
if not marker.exists():
    missing=sql("SELECT to_regclass('composite.literal_assets') IS NULL")=='t'
    if not missing:
        assert sql("SELECT pg_get_userbyid(relowner) FROM pg_class WHERE oid='composite.literal_assets'::regclass")=='life_owner'
        assert sql("SELECT count(*) FROM composite.literal_assets")=='0'
        assert sql("SELECT string_agg(column_name,',' ORDER BY ordinal_position) FROM information_schema.columns WHERE table_schema='composite' AND table_name='literal_assets'")== 'tenant,part,label,geom'
    if missing: sql("CREATE TABLE composite.literal_assets (tenant text NOT NULL,part bigint NOT NULL,label text NOT NULL DEFAULT 'original',geom geometry(Point,4326) DEFAULT ST_Point(127,37,4326),PRIMARY KEY(tenant,part)); GRANT SELECT,INSERT,UPDATE,DELETE ON composite.literal_assets TO store_app")
    values=','.join("('"+c.replace("'","''")+"',7)" for c in components)
    sql('INSERT INTO composite.literal_assets(tenant,part) VALUES '+values)
    marker.write_text(json.dumps({'ownedOnly':True,'components':components,'rowCount':len(components),'originalHashes':before},ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
assert json.loads(marker.read_text(encoding='utf-8'))['components']==components
kind='native' if '--native' in sys.argv else 'reference'
live=json.loads((E/('native-live.json' if kind=='native' else 'reference-live.json')).read_text())
base=live['baseUrl'];assert base.startswith('http://127.0.0.1:')
auth='Bearer '+json.loads((E/'private/native/auth.json').read_text())['admin'] if kind=='native' else 'Basic '+base64.b64encode(b'admin:geoserver').decode()
artifact=json.loads((E/'artifact.json').read_text()) if kind=='native' else None
prefix='literal-'+(artifact['sha256'][:8] if artifact else 'reference')
target=E/(prefix+'.json')
state=json.loads(target.read_text(encoding='utf-8')) if target.exists() else {'kind':kind,'live':live,'originalBefore':before,'requests':[],'cases':[],'published':False}
def save():
    state['originalAfter']=baseline(); assert state['originalAfter']==before
    target.write_text(json.dumps(state,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
def call(method,path,body=None,content='application/json'):
    data=json.dumps(body).encode() if isinstance(body,dict) else body.encode() if isinstance(body,str) else None
    req=urllib.request.Request(base+path,data=data,method=method,headers={'Authorization':auth,'Content-Type':content})
    try:
        with urllib.request.urlopen(req,timeout=30) as r: status,raw=r.status,r.read()
    except urllib.error.HTTPError as ex: status,raw=ex.code,ex.read()
    assert auth.encode() not in raw
    name=f'{prefix}-{len(state["requests"]):03d}.bin';assert not (E/name).exists();(E/name).write_bytes(raw)
    state['requests'].append({'method':method,'path':path,'status':status,'body':name,'sha256':hashlib.sha256(raw).hexdigest(),'requestSha256':hashlib.sha256(data).hexdigest() if data else None});save()
    return status,raw
if not state['published']:
    status,existing=call('GET','/rest/workspaces/qa/datastores/composite_visibility_20261103/featuretypes/literal_assets.json')
    if status==200:
        resource=json.loads(existing)['featureType']
        assert resource['name']=='literal_assets' and resource['nativeName']=='literal_assets'
        state['catalogSetupReused']=True
    else:
        assert status==404,status
        status,_=call('POST','/rest/workspaces/qa/datastores/composite_visibility_20261103/featuretypes.json',{'featureType':{'name':'literal_assets','nativeName':'literal_assets','srs':'EPSG:4326'}})
        assert status==201,status
    state['published']=True;save()
for version in ['1.0.0','1.1.0','2.0.0']:
    args={'SERVICE':'WFS','VERSION':version,'REQUEST':'GetFeature','TYPENAMES' if version=='2.0.0' else 'TYPENAME':'qa:literal_assets','OUTPUTFORMAT':'application/json'}
    status,raw=call('GET','/ows?'+urllib.parse.urlencode(args));assert status==200
    rows=json.loads(raw)['features'];assert len(rows)==len(components)
    for component in components:
        fid='literal_assets.'+component+'.7'
        row=next(f for f in rows if f['id']==fid)
        for transport in ['kvp-filter','xml']:
            key=[version,component,transport]
            if any(c['key']==key for c in state['cases']):continue
            modern=version=='2.0.0';ns='http://www.opengis.net/fes/2.0' if modern else 'http://www.opengis.net/ogc';p='fes' if modern else 'ogc'
            filter=f'<{p}:Filter xmlns:{p}="{ns}"><{p}:{"ResourceId rid" if modern else "FeatureId fid"}={quoteattr(fid if modern else urllib.parse.quote(fid,safe="._-"))}/></{p}:Filter>'
            if transport=='kvp-filter': status,result=call('GET','/ows?'+urllib.parse.urlencode({**args,'FILTER':filter}))
            else:
                wfs='http://www.opengis.net/wfs/2.0' if modern else 'http://www.opengis.net/wfs'
                query=f'<wfs:GetFeature xmlns:wfs="{wfs}" xmlns:qa="http://example.test/qa" service="WFS" version="{version}" outputFormat="application/json"><wfs:Query {"typeNames" if modern else "typeName"}="qa:literal_assets">{filter}</wfs:Query></wfs:GetFeature>'
                # The owned workspace namespace is read from its catalog, never guessed.
                status,namespace=call('GET','/rest/namespaces/qa.json');assert status==200
                query=query.replace('http://example.test/qa',json.loads(namespace)['namespace']['uri'])
                status,result=call('POST','/ows',query,'application/xml')
            assert status==200,(key,status)
            found=json.loads(result)['features'];assert len(found)==1 and found[0]['id']==fid,(key,found)
            assert found[0]['properties']==row['properties']
            state['cases'].append({'key':key,'id':fid,'properties':row['properties']});save()
state['status']='PASS';save();print(kind+' literal identity cases '+str(len(state['cases']))+'; original rows preserved',flush=True)
