from pathlib import Path
import base64,hashlib,json,time,urllib.request,urllib.error,urllib.parse,xml.etree.ElementTree as ET
R=Path.cwd();E=Path(__file__).resolve().parent;S=E/'private/native-fixed';read=lambda p:json.loads(p.read_text(encoding='utf-8'));auth=read(S/'auth.json');bases={n:read(E/(n+'-live.json'))['baseUrl'] for n in ['native','reference']};auth['reference']='Basic '+base64.b64encode(b'admin:geoserver').decode();rows=[];bodies=E/'key-bodies';bodies.mkdir()
def call(product,path,method='GET',obj=None,who='admin'):
 headers={'Authorization':auth['reference'] if product=='reference' else auth[who],'Content-Type':'application/json'}
 req=urllib.request.Request(bases[product]+path,data=json.dumps(obj).encode() if obj is not None else None,headers=headers,method=method)
 try:
  with urllib.request.urlopen(req,timeout=30) as r:return r.status,dict(r.headers),r.read()
 except urllib.error.HTTPError as e:return e.code,dict(e.headers),e.read()
store='/rest/workspaces/ne/datastores/NaturalEarth.json'
status,_,b=call('reference',store);assert status==200;detail=json.loads(b)['dataStore'];parameters={x['@key']:x.get('$','') for x in detail['connectionParameters']['entry']}
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
files=[R/'packaging/sample-data/data/ne/natural_earth.gpkg',E/'reference/data/data/ne/natural_earth.gpkg',S/'data/data/ne/natural_earth.gpkg'];before={str(p.relative_to(R)):sha(p) for p in files};assert len(set(before.values()))==1
def set_visibility(exposed):
 params=parameters|{'Expose primary keys':str(exposed).lower()}
 assert call('reference',store,'PUT',{'dataStore':{'name':'NaturalEarth','connectionParameters':params}})[0]==200
 assert call('native',store,'PUT',{'dataStore':{'name':'NaturalEarth','type':'GeoPackage','connectionParameters':{'exposePrimaryKeys':exposed}}})[0]==200
for phase,exposed in [('default',False),('exposed',True),('hidden',False),('restart',True)]:
 if phase!='default':set_visibility(exposed)
 if phase=='restart':
  marker=S/'restarted.json';old=marker.read_bytes() if marker.exists() else None;(S/'restart').touch();deadline=time.monotonic()+45
  while time.monotonic()<deadline:
   try:
    if marker.exists() and marker.read_bytes()!=old and call('native','/health/ready')[0]==200:break
   except OSError:pass
   time.sleep(.25)
  else:raise RuntimeError('fixed Native restart deadline')
 status,headers,b=call('native',store);assert status==200;view=json.loads(b)['dataStore']['connectionParameters'];assert view=={'redacted':True,'exposePrimaryKeys':exposed};etag=headers.get('etag',headers.get('ETag'))
 assert call('native',store,'PUT',{'dataStore':{'name':'NaturalEarth','connectionParameters':{'exposePrimaryKeys':not exposed}}},'reader')[0]==403
 assert call('native',store,'PUT',{'dataStore':{'name':'NaturalEarth','connectionParameters':{'exposePrimaryKeys':'invalid'}}})[0]==400
 status,h,b=call('native',store);assert status==200 and json.loads(b)['dataStore']['connectionParameters']==view;assert h.get('etag',h.get('ETag'))==etag
 for version in ['1.0.0','1.1.0','2.0.0']:
  q={'SERVICE':'WFS','VERSION':version,'REQUEST':'GetFeature','TYPENAMES' if version=='2.0.0' else 'TYPENAME':'ne:populated_places','OUTPUTFORMAT':'application/json','RESOURCEID' if version=='2.0.0' else 'FEATUREID':'populated_places.1'};path='/wfs?'+urllib.parse.urlencode(q);pair={}
  for product in ['native','reference']:
   status,_,body=call(product,path);assert status==200;obj=json.loads(body);assert obj['type']=='FeatureCollection' and len(obj['features'])==1
   f=obj['features'][0];assert f['id']=='populated_places.1';assert ('fid' in f['properties'])==exposed
   pair[product]={'id':f['id'],'properties':f['properties'],'geometry':f['geometry']};(bodies/(product+'-'+phase+'-'+version+'.bin')).write_bytes(body)
  assert pair['native']==pair['reference'],(phase,version)
  rows.append({'phase':phase,'version':version,'exposed':exposed,'fidUnchanged':True,'featuresEqual':True})
 for product in ['native','reference']:
  path='/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=DescribeFeatureType&TYPENAMES=ne:populated_places';status,_,body=call(product,path);assert status==200;root=ET.fromstring(body);fields=[x.get('name') for x in root.iter() if x.tag.split('}')[-1]=='element'];assert ('fid' in fields)==exposed;(bodies/(product+'-'+phase+'-schema.bin')).write_bytes(body)
 rows.append({'phase':phase,'readerDeniedWithoutMutation':True,'invalidBooleanWithoutMutation':True,'nonSecretViewOnly':True,'schemaVisibilityMatches':True})
set_visibility(False)
after={str(p.relative_to(R)):sha(p) for p in files};assert before==after
(E/'primary-key-results.json').write_text(json.dumps({'pass':True,'cases':rows,'featurePairsEqual':12,'schemaChecks':8,'roleInvalidNoMutationPhases':4,'restartPreserved':True,'sourceFilesUnchanged':before,'operatingDataTouched':False},indent=2)+'\n');print('Primary key visibility:12 feature pairs/8schemas/4role-invalid phases/restart PASS',flush=True)
