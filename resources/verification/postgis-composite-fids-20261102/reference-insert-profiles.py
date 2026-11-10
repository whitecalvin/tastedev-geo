"""Observe fixed-reference identity profiles without retaining probe rows."""
from pathlib import Path
import base64, hashlib, json, os, subprocess, urllib.parse, urllib.request
import xml.etree.ElementTree as ET
R=Path.cwd();E=Path(__file__).resolve().parent
base=json.loads((E/'reference-live.json').read_text())['baseUrl'];assert base.startswith('http://127.0.0.1:')
d=json.loads((E/'private/environment.json').read_text())
env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','GEOSERVER','TASTEGEO'))}
psql=[str(R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'),'-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d','tastegeo_composite_20261102']
def sql(text):return subprocess.check_output(psql+['-c',text],env=env,text=True,encoding='utf-8').strip()
assert Path(sql("SELECT current_setting('data_directory')")).resolve()==(E/'private/pgdata').resolve()
assert sql('SELECT marker FROM public.test_environment')==d['marker']
def digest():return hashlib.sha256(sql("SELECT jsonb_agg(to_jsonb(t) ORDER BY tenant,part)::text FROM composite.assets t").encode()).hexdigest()
before=digest();records=[];cases=[]
target=E/'reference-insert-profiles.json';assert not target.exists()
def save():target.write_text(json.dumps({'reference':'43aad8a/fbf8bbc9','cases':cases,'requests':records,'baseline':before,'operatingDataTouched':False},indent=2)+'\n',encoding='utf-8',newline='\n')
def call(path,body=None):
 req=urllib.request.Request(base+path,data=body.encode() if body else None,headers={'Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode(),**({'Content-Type':'application/xml'} if body else {})})
 with urllib.request.urlopen(req,timeout=30) as response:status,data=response.status,response.read()
 name=f'reference-insert-profiles-{len(records):02d}.bin';assert not (E/name).exists();(E/name).write_bytes(data)
 records.append({'path':path,'requestXml':body,'status':status,'body':name,'sha256':hashlib.sha256(data).hexdigest()});save();return data
for version,mode in [('1.0.0',''),('1.1.0',''),('2.0.0',''),('1.0.0','UseExisting'),('1.1.0','UseExisting'),('2.0.0','UseExisting'),('1.1.0','ReplaceDuplicate')]:
 index=len(cases);label='identity_profile_'+str(index);requested=f'assets.explicit_reference_{index}.73'
 assert sql(f"SELECT count(*) FROM composite.assets WHERE label='{label}' OR tenant='explicit_reference_{index}'")=='0'
 wfs='http://www.opengis.net/wfs/2.0' if version=='2.0.0' else 'http://www.opengis.net/wfs'
 gml='http://www.opengis.net/gml/3.2' if version=='2.0.0' else 'http://www.opengis.net/gml'
 def wrap(body):return f'<wfs:Transaction xmlns:wfs="{wfs}" xmlns:gml="{gml}" xmlns:f="urn:qa" xmlns:ogc="http://www.opengis.net/ogc" xmlns:fes="http://www.opengis.net/fes/2.0" service="WFS" version="{version}">{body}</wfs:Transaction>'
 attr=f' idgen="{mode}"' if mode else ''
 data=call('/ows',wrap(f'<wfs:Insert{attr}><f:assets gml:id="{requested}"><f:label>{label}</f:label></f:assets></wfs:Insert>'))
 root=ET.fromstring(data);failure=any(n.tag.split('}')[-1] in ['Exception','ServiceException','FAILED'] for n in root.iter())
 if failure:
  assert digest()==before;cases.append({'version':version,'mode':mode or 'default','rejected':True});save();continue
 ids=[n.attrib.get('fid') or n.attrib.get('rid') for n in root.iter() if n.tag.split('}')[-1] in ['FeatureId','ResourceId']]
 assert len(ids)==1 and ids[0]
 fid=ids[0]
 params={'service':'WFS','request':'GetFeature','version':version,'typeNames' if version=='2.0.0' else 'typeName':'qa:assets','featureID':fid,'outputFormat':'application/json'}
 features=json.loads(call('/ows?'+urllib.parse.urlencode(params)))['features'];assert len(features)==1 and features[0]['properties']['label']==label
 selected=features[0]
 filt=f'<fes:Filter><fes:ResourceId rid="{fid}"/></fes:Filter>' if version=='2.0.0' else f'<ogc:Filter><ogc:FeatureId fid="{fid}"/></ogc:Filter>'
 deleted=ET.fromstring(call('/ows',wrap(f'<wfs:Delete typeName="f:assets">{filt}</wfs:Delete>')))
 assert not any(n.tag.split('}')[-1] in ['Exception','ServiceException','FAILED'] for n in deleted.iter())
 assert digest()==before
 cases.append({'version':version,'mode':mode or 'default','rejected':False,'requestedFid':requested,'actualFid':fid,'preserved':fid==requested,'properties':selected['properties'],'geometry':selected['geometry'],'baselineRestored':True});save()
print('Fixed-reference insertion profiles observed:',len(cases),'all successful probe rows removed via returned FIDs.')
