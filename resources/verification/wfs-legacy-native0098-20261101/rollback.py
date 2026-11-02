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

for product in ['reference','native']:
 schema=product
 for version in ['1.0.0','1.1.0']:
  head=f'<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs" xmlns:qa="urn:qa" xmlns:gml="http://www.opengis.net/gml" xmlns:ogc="http://www.opengis.net/ogc" service="WFS" version="{version}">'
  for level in ['BASIC','TRANSACTIONAL','COMPLETE']:
   assert call(product,'/rest/services/wfs/settings.json',json.dumps({'wfs':{'serviceLevel':level}}).encode())[0]==200
   before=sql(f'SELECT json_agg(t) FROM (SELECT id,name,ST_AsEWKB(geom)::text geom FROM {schema}.points ORDER BY id)t')
   update='<wfs:Update typeName="qa:points"><wfs:Property><wfs:Name>name</wfs:Name><wfs:Value>must_rollback</wfs:Value></wfs:Property><ogc:Filter><ogc:FeatureId fid="points.1"/></ogc:Filter></wfs:Update>'
   position='<gml:coordinates>127,37</gml:coordinates>' if version=='1.0.0' else '<gml:pos>127 37</gml:pos>'
   insert='<wfs:Insert><qa:points><qa:name>reject_marker_policy</qa:name><qa:geom><gml:Point srsName="EPSG:4326">'+position+'</gml:Point></qa:geom></qa:points></wfs:Insert>'
   status,b=call(product,'/wfs',(head+update+insert+'</wfs:Transaction>').encode(),'application/xml');assert b'Exception' in b or b'FAILED' in b
   after=sql(f'SELECT json_agg(t) FROM (SELECT id,name,ST_AsEWKB(geom)::text geom FROM {schema}.points ORDER BY id)t');assert after==before
   name=product+'-'+version+'-'+level+'-rollback';(E/(name+'.bin')).write_bytes(b);records.append({'product':product,'version':version,'level':level,'status':status,'dataUnchanged':True,'mechanism':'BASIC before DML' if level=='BASIC' else 'Valid update followed by actual SQL CHECK failure'});(E/'rollback-progress.json').write_text(json.dumps({'cases':records},indent=2)+'\n');print(name,'PASS',flush=True)
 assert call(product,'/rest/services/wfs/settings.json',b'{"wfs":{"serviceLevel":"COMPLETE"}}')[0]==200

import runpy
runpy.run_path(str(E/'resume-rollback-summary.py'),run_name='__main__')
