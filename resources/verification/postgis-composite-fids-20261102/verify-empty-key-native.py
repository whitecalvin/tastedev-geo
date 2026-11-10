"""Reuse the fixed reference success; validate only the new Native artifact."""
from pathlib import Path
import hashlib,json,os,subprocess,urllib.request,urllib.error
import xml.etree.ElementTree as ET
E=Path(__file__).resolve().parent
prior=json.loads((E/'use-existing-empty-205c31cf.json').read_text(encoding='utf-8'))
assert prior['cases'][0]=={'product':'reference','rejected':False,'returnedIds':['literal_assets..173']}
for record in prior['requests']:assert hashlib.sha256((E/record['body']).read_bytes()).hexdigest()==record['sha256']
live=json.loads((E/'native-live.json').read_text());a=json.loads((E/'artifact.json').read_text());auth=json.loads((E/'private/native/auth.json').read_text());d=json.loads((E/'private/environment.json').read_text())
assert live['nativeSha256']==a['sha256'] and hashlib.sha256(Path(a['path']).read_bytes()).hexdigest()==a['sha256']
prefix='use-existing-empty-'+a['sha256'][:8];target=E/(prefix+'.json');assert not target.exists()
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS'))};env['PGCLIENTENCODING']='UTF8'
psql=['resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe','-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(q):return subprocess.check_output(psql,input=q.encode(),env=env).decode().strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve()
assert sql('SELECT marker FROM public.test_environment')==d['marker']
snapshot=lambda:hashlib.sha256(sql('SELECT jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text FROM composite.literal_assets t').encode()).hexdigest()
baseline=snapshot();assert baseline==json.loads((E/'literal-edit-fixture.json').read_text(encoding='utf-8'))['originalTableSha256']
result={'nativeSha256':a['sha256'],'referenceReused':'use-existing-empty-205c31cf.json','referenceSha256':hashlib.sha256((E/'use-existing-empty-205c31cf.json').read_bytes()).hexdigest(),'requests':[],'status':'RUNNING'}
def call(xml):
 try:
  with urllib.request.urlopen(urllib.request.Request(live['baseUrl']+'/ows',data=xml.encode(),headers={'Authorization':'Bearer '+auth['admin'],'Content-Type':'application/xml'}),timeout=30) as response:status,raw=response.status,response.read()
 except urllib.error.HTTPError as ex:status,raw=ex.code,ex.read()
 name=prefix+'-'+str(len(result['requests']))+'.xml';assert not(E/name).exists();(E/name).write_bytes(raw);result['requests'].append({'status':status,'requestXml':xml,'body':name,'sha256':hashlib.sha256(raw).hexdigest()});target.write_text(json.dumps(result,indent=2)+'\n');return ET.fromstring(raw)
root=call(prior['requests'][0]['requestXml'])
assert not any(e.tag.split('}')[-1] in ['Exception','ServiceException','FAILED'] for e in root.iter())
ids=[e.attrib['fid'] for e in root.iter() if e.tag.split('}')[-1]=='FeatureId' and 'fid' in e.attrib]
assert ids==['literal_assets..173']
assert sql("SELECT label FROM composite.literal_assets WHERE tenant='' AND part=173")=='empty-existing-probe'
root=call(prior['requests'][1]['requestXml'])
assert not any(e.tag.split('}')[-1] in ['Exception','ServiceException','FAILED'] for e in root.iter())
assert snapshot()==baseline
root=call(prior['requests'][0]['requestXml'].replace('literal_assets..173','literal_assets.invalid.'))
assert any(e.tag.split('}')[-1] in ['Exception','ServiceException','FAILED'] for e in root.iter())
assert snapshot()==baseline
result.update(status='PASS',matchesReference=True,exactReturnedIds=ids,emptyNumericStillRejected=True,baselineSha256=baseline,finalSha256=snapshot());target.write_text(json.dumps(result,indent=2)+'\n');print('New Native matches fixed WFS1.1 empty text UseExisting; empty numeric remains rejected; baseline restored')
