"""Check a valid empty text key in the fixed WFS 1.1 UseExisting contract."""
from pathlib import Path
import base64,hashlib,json,os,subprocess,urllib.request,urllib.error
import xml.etree.ElementTree as ET
E=Path(__file__).resolve().parent
d=json.loads((E/'private/environment.json').read_text());n=json.loads((E/'native-live.json').read_text());r=json.loads((E/'reference-live.json').read_text());a=json.loads((E/'private/native/auth.json').read_text())
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))};env['PGCLIENTENCODING']='UTF8'
psql=['resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe','-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(q):return subprocess.check_output(psql,input=q.encode(),env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve()
assert sql('SELECT marker FROM public.test_environment')==d['marker']
assert sql('SELECT count(*) FROM composite.literal_assets')=='13'
before=sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.literal_assets t')
prefix='use-existing-empty-'+n['nativeSha256'][:8];target=E/(prefix+'.json');assert not target.exists()
result={'nativeSha256':n['nativeSha256'],'cases':[],'requests':[]}
def call(product,content):
 base=n['baseUrl'] if product=='native' else r['baseUrl']
 auth='Bearer '+a['admin'] if product=='native' else 'Basic '+base64.b64encode(b'admin:geoserver').decode()
 xml='<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs" xmlns:gml="http://www.opengis.net/gml" xmlns:f="urn:qa" xmlns:ogc="http://www.opengis.net/ogc" service="WFS" version="1.1.0">'+content+'</wfs:Transaction>'
 try:
  with urllib.request.urlopen(urllib.request.Request(base+'/ows',data=xml.encode(),headers={'Authorization':auth,'Content-Type':'application/xml'}),timeout=30) as response:status,raw=response.status,response.read()
 except urllib.error.HTTPError as ex:status,raw=ex.code,ex.read()
 name=prefix+'-'+str(len(result['requests']))+'.xml';assert not(E/name).exists();(E/name).write_bytes(raw);result['requests'].append({'product':product,'status':status,'requestXml':xml,'body':name,'sha256':hashlib.sha256(raw).hexdigest()});return ET.fromstring(raw)
for product in ['reference','native']:
 root=call(product,'<wfs:Insert idgen="UseExisting"><f:literal_assets gml:id="literal_assets..173"><f:label>empty-existing-probe</f:label></f:literal_assets></wfs:Insert>')
 rejected=any(e.tag.split('}')[-1] in ['Exception','ServiceException','FAILED'] for e in root.iter())
 ids=[e.attrib['fid'] for e in root.iter() if e.tag.split('}')[-1]=='FeatureId' and 'fid' in e.attrib]
 case={'product':product,'rejected':rejected,'returnedIds':ids}
 if not rejected:
  assert ids==['literal_assets..173'],ids
  assert sql("SELECT label FROM composite.literal_assets WHERE tenant='' AND part=173")=='empty-existing-probe'
  deleted=call(product,'<wfs:Delete typeName="f:literal_assets"><ogc:Filter><ogc:FeatureId fid="literal_assets..173"/></ogc:Filter></wfs:Delete>')
  assert not any(e.tag.split('}')[-1] in ['Exception','ServiceException','FAILED'] for e in deleted.iter())
 assert sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.literal_assets t')==before
 result['cases'].append(case);target.write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
result['baselineUnchanged']=True;target.write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n',encoding='utf-8');print(json.dumps(result['cases']))
