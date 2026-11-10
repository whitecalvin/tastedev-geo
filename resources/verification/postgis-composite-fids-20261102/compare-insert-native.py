"""Reuse fixed reference inputs and raw results, compare only the new Native."""
from pathlib import Path
import hashlib, json, os, subprocess, urllib.error, urllib.parse, urllib.request
import xml.etree.ElementTree as ET
R=Path.cwd();E=Path(__file__).resolve().parent
reference=json.loads((E/'reference-insert-profiles.json').read_text())
for record in reference['requests']:
 assert hashlib.sha256((E/record['body']).read_bytes()).hexdigest()==record['sha256']
live=json.loads((E/'native-live.json').read_text());artifact=json.loads((E/'artifact.json').read_text());assert live['nativeSha256']==artifact['sha256']
assert hashlib.sha256((R/artifact['path']).read_bytes()).hexdigest()==artifact['sha256']
assert live['baseUrl'].startswith('http://127.0.0.1:')
d=json.loads((E/'private/environment.json').read_text());auth=json.loads((E/'private/native/auth.json').read_text())
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','GEOSERVER','TASTEGEO'))}
psql=[str(R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(text):return subprocess.check_output(psql+['-c',text],env=env,text=True,encoding='utf-8').strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve()
assert sql('SELECT marker FROM public.test_environment')==d['marker']
def digest():return hashlib.sha256(sql("SELECT jsonb_agg(to_jsonb(t) ORDER BY tenant,part)::text FROM composite.assets t").encode()).hexdigest()
assert digest()==reference['baseline'],'Reference source-table input changed'
prefix='insert-compare-'+artifact['sha256'][:8];target=E/(prefix+'.json');assert not target.exists()
requests=[];cases=[]
def save():target.write_text(json.dumps({'candidate':artifact['sha256'],'referenceReused':'reference-insert-profiles.json','referenceSha256':hashlib.sha256((E/'reference-insert-profiles.json').read_bytes()).hexdigest(),'cases':cases,'requests':requests,'same':sum(c['equal'] for c in cases),'different':sum(not c['equal'] for c in cases),'operatingDataTouched':False},indent=2)+'\n',encoding='utf-8',newline='\n')
def call(path,body=None):
 req=urllib.request.Request(live['baseUrl']+path,data=body.encode() if body else None,headers={'Authorization':'Bearer '+auth['admin'],**({'Content-Type':'application/xml'} if body else {})})
 try:
  with urllib.request.urlopen(req,timeout=30) as response:status,data=response.status,response.read()
 except urllib.error.HTTPError as error:status,data=error.code,error.read()
 assert auth['admin'].encode() not in data and auth['reader'].encode() not in data
 name=f'{prefix}-{len(requests):02d}.bin';assert not (E/name).exists();(E/name).write_bytes(data)
 requests.append({'path':path,'requestXml':body,'status':status,'body':name,'sha256':hashlib.sha256(data).hexdigest()});save();return status,data
for index,expected in enumerate(reference['cases']):
 body=reference['requests'][index*3]['requestXml'];assert body
 status,data=call('/ows',body);root=ET.fromstring(data)
 failed=any(n.tag.split('}')[-1] in ['Exception','ServiceException','FAILED'] for n in root.iter())
 if failed:
  assert digest()==reference['baseline'];cases.append({'version':expected['version'],'mode':expected['mode'],'equal':expected['rejected'],'nativeRejected':True,'httpStatus':status});save();continue
 ids=[n.attrib.get('fid') or n.attrib.get('rid') for n in root.iter() if n.tag.split('}')[-1] in ['FeatureId','ResourceId']]
 assert len(ids)==1 and ids[0];fid=ids[0]
 version=expected['version'];params={'service':'WFS','version':version,'request':'GetFeature','typeNames' if version=='2.0.0' else 'typeName':'qa:assets','featureID':fid,'outputFormat':'application/json'}
 status,data=call('/ows?'+urllib.parse.urlencode(params));found=json.loads(data)['features'];assert status==200 and len(found)==1
 actual=found[0];assert actual['id']==fid
 props=actual['properties'];assert fid==f"assets.{props['tenant']}.{props['part']}"
 assert props['label']==expected['properties']['label']
 preserved=fid==expected['requestedFid'];native_props=dict(props);reference_props=dict(expected['properties'])
 if not expected['preserved']:
  assert not preserved and '.' not in props['tenant'];native_props['tenant']=reference_props['tenant']='<generated opaque key>'
 equal=preserved==expected['preserved'] and native_props==reference_props and actual['geometry']==expected['geometry']
 filt=f'<fes:Filter><fes:ResourceId rid="{fid}"/></fes:Filter>' if version=='2.0.0' else f'<ogc:Filter><ogc:FeatureId fid="{fid}"/></ogc:Filter>'
 wfs='http://www.opengis.net/wfs/2.0' if version=='2.0.0' else 'http://www.opengis.net/wfs'
 status,data=call('/ows',f'<wfs:Transaction xmlns:wfs="{wfs}" xmlns:f="urn:qa" xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:ogc="http://www.opengis.net/ogc" service="WFS" version="{version}"><wfs:Delete typeName="f:assets">{filt}</wfs:Delete></wfs:Transaction>')
 assert status==200 and not any(n.tag.split('}')[-1] in ['Exception','ServiceException','FAILED'] for n in ET.fromstring(data).iter())
 assert digest()==reference['baseline']
 cases.append({'version':version,'mode':expected['mode'],'equal':equal,'nativeFid':fid,'preserved':preserved,'identityDispositionMatches':preserved==expected['preserved'],'propertiesMatchExceptGeneratedNonce':native_props==reference_props,'geometryMatches':actual['geometry']==expected['geometry'],'nativeGeometry':actual['geometry'],'referenceGeometry':expected['geometry'],'baselineRestored':True});save()
print('New Native insertion profiles:',sum(c['equal'] for c in cases),'equal;',sum(not c['equal'] for c in cases),'different; baseline restored')
