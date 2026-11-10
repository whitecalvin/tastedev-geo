"""Finish the one owned reference insert and record its actual identity contract."""
from pathlib import Path
import base64, hashlib, json, os, subprocess, urllib.error, urllib.parse, urllib.request
import xml.etree.ElementTree as ET

R=Path.cwd(); E=Path(__file__).resolve().parent
old=json.loads((E/'write-workflow-27b68a63.json').read_text())
assert old['status']=='FAILED' and len(old['requests'])==26
insert=old['requests'][-2]; query=old['requests'][-1]
assert insert['product']=='reference' and insert['status']==200 and query['product']=='reference'
for item in [insert,query]:
    assert hashlib.sha256((E/item['body']).read_bytes()).hexdigest()==item['sha256']
fid=next(node.attrib['fid'] for node in ET.fromstring((E/insert['body']).read_bytes()).iter() if node.tag.endswith('FeatureId'))
assert fid.startswith('assets.fid--') and len(fid.split('.'))==3
_,tenant,part=fid.split('.')
assert part.isdigit() and all(c.isalnum() or c in '_-' for c in tenant)
base=json.loads((E/'reference-live.json').read_text())['baseUrl']
assert base.startswith('http://127.0.0.1:')
d=json.loads((E/'private/environment.json').read_text())
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','GEOSERVER','TASTEGEO'))}
psql=[str(R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(text): return subprocess.check_output(psql+['-c',text],env=env,text=True,encoding='utf-8').strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve()
assert sql('SELECT marker FROM public.test_environment')==d['marker']
assert sql(f"SELECT count(*) FROM composite.assets WHERE tenant='{tenant}' AND part={part} AND label='created'")=='1'
records=[]
def call(path,body=None):
    req=urllib.request.Request(base+path,data=body.encode() if body else None,headers={'Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode(),**({'Content-Type':'application/xml'} if body else {})})
    with urllib.request.urlopen(req,timeout=30) as response: status,data=response.status,response.read()
    name=f'reference-insert-identity-{len(records):02d}.bin';assert not (E/name).exists();(E/name).write_bytes(data)
    records.append({'status':status,'path':path,'requestXml':body,'body':name,'sha256':hashlib.sha256(data).hexdigest()})
    return status,data
status,body=call('/ows?'+urllib.parse.urlencode({'service':'WFS','version':'1.0.0','request':'GetFeature','typeName':'qa:assets','featureID':fid,'outputFormat':'application/json'}))
found=json.loads(body)['features'];assert len(found)==1 and found[0]['id']==fid
assert found[0]['properties']['tenant']==tenant and found[0]['properties']['part']==int(part)
status,body=call('/ows',f'<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs" xmlns:f="urn:qa" xmlns:ogc="http://www.opengis.net/ogc" service="WFS" version="1.0.0"><wfs:Delete typeName="f:assets"><ogc:Filter><ogc:FeatureId fid="{fid}"/></ogc:Filter></wfs:Delete></wfs:Transaction>')
assert any(node.tag.endswith('SUCCESS') for node in ET.fromstring(body).iter())
final={table:hashlib.sha256(sql(f'SELECT COALESCE(jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text,\'[]\') FROM composite.{table} t').encode()).hexdigest() for table in ['assets','uuid_assets','numeric_assets']}
assert final==old['baseline']
(E/'reference-insert-identity.json').write_text(json.dumps({'status':'CONFIRMED_IMPLEMENTATION_GAP','originalAttempt':'write-workflow-27b68a63.json','referenceGeneratedFid':fid,'providedTenant':'qa_write_reference_1_0_0','providedPart':73,'referenceIgnoredProvidedKeys':True,'nativeUsedProvidedKeys':True,'referenceReturnedFidQueriesActualRow':True,'ownedInsertedRowDeletedViaWfs':True,'baselineRestored':True,'final':final,'requests':records,'source':'fixed43aad8a src/wfs-core/src/main/java/org/geoserver/wfs/InsertElementHandler.java:101-113','remaining':'Implement explicit insertion identity generation/use-existing semantics across WFS, datastore and Admin; independent native CRUD successes do not prove reference insertion parity','operatingDataTouched':False},indent=2)+'\n',encoding='utf-8',newline='\n')
print('Reference insert key-generation difference confirmed; returned FID queried and owned row deleted; fixture baseline restored.')
