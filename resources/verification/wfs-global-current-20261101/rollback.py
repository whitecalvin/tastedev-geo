from pathlib import Path
import base64,json,subprocess,urllib.request,urllib.error
R=Path.cwd();E=Path(__file__).resolve().parent;d=json.loads((E/'private/environment.json').read_text());auth=json.loads((E/'native-write-current/auth.json').read_text());bases={'native':json.loads((E/'native-write-current-live.json').read_text())['baseUrl'],'reference':json.loads((E/'reference-live.json').read_text())['baseUrl']};admin={'native':auth['admin'],'reference':'Basic '+base64.b64encode(b'admin:geoserver').decode()};cli=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe';records=[]
def sql(q):return subprocess.check_output([str(cli),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d',d['database'],'-c',q],text=True).strip()
assert sql('SELECT marker FROM public.test_environment')==d['workflowMarker']
def call(product,path,body,content='application/json'):
    req=urllib.request.Request(bases[product]+path,data=body,headers={'Authorization':admin[product],'Content-Type':content},method='PUT' if 'settings' in path else 'POST')
    try:
        with urllib.request.urlopen(req,timeout=30) as r:return r.status,r.read()
    except urllib.error.HTTPError as e:return e.code,e.read()
head='<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:qa="urn:qa" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:fes="http://www.opengis.net/fes/2.0" service="WFS" version="2.0.0">'
for product in ['reference','native']:
    schema=product
    for level in ['BASIC','TRANSACTIONAL','COMPLETE']:
        assert call(product,'/rest/services/wfs/settings.json',json.dumps({'wfs':{'serviceLevel':level}}).encode())[0]==200
        before=sql(f'SELECT json_agg(t) FROM (SELECT id,name,ST_AsEWKB(geom)::text geom FROM {schema}.points ORDER BY id)t')
        update='<wfs:Update typeName="qa:points"><wfs:Property><wfs:ValueReference>name</wfs:ValueReference><wfs:Value>must_rollback</wfs:Value></wfs:Property><fes:Filter><fes:ResourceId rid="points.1"/></fes:Filter></wfs:Update>'
        insert='<wfs:Insert><qa:points><qa:name>reject_marker_policy</qa:name><qa:geom><gml:Point srsName="EPSG:4326"><gml:pos>127 37</gml:pos></gml:Point></qa:geom></qa:points></wfs:Insert>'
        status,b=call(product,'/wfs',(head+update+insert+'</wfs:Transaction>').encode(),'application/xml');assert b'Exception' in b and b'totalInserted>1' not in b
        after=sql(f'SELECT json_agg(t) FROM (SELECT id,name,ST_AsEWKB(geom)::text geom FROM {schema}.points ORDER BY id)t');assert after==before
        name=product+'-'+level+'-rollback';(E/(name+'.bin')).write_bytes(b);records.append({'product':product,'level':level,'status':status,'dataUnchanged':True,'mechanism':'BASIC guard before DML' if level=='BASIC' else 'Valid update then valid-shaped insert rejected by a real PostgreSQL CHECK constraint'});print(name,'PASS',flush=True)
    assert call(product,'/rest/services/wfs/settings.json',b'{"wfs":{"serviceLevel":"COMPLETE"}}')[0]==200
rows={p:sql(f'SELECT json_agg(t) FROM (SELECT id,name,ST_AsText(geom) geom FROM {p}.points ORDER BY id)t') for p in ['native','reference']};assert rows['native']==rows['reference']
assert sql('SELECT count(*) FROM native.policy_features')=='0';assert sql('SELECT count(*) FROM native.policy_mutations')=='0'
log=(E/'private/postgres.log').read_text(encoding='utf-8',errors='replace');assert log.count('reject_marker_policy')>=4
(E/'rollback-results.json').write_text(json.dumps({'cases':records,'realCheckFailureSeenInOwnedPgLog':True,'nativeReferenceBusinessRowsEqual':True,'lockFeaturesAndMutationPermitsReleased':True,'finalRowSnapshot':json.loads(rows['native'])},indent=2)+'\n')
