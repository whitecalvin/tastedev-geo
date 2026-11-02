from pathlib import Path
import base64,hashlib,json,time,urllib.request,urllib.error,urllib.parse,xml.etree.ElementTree as ET
R=Path.cwd();E=Path(__file__).resolve().parent;S=E/'private/native-absent-final';read=lambda p:json.loads(p.read_text(encoding='utf-8'));auth=read(S/'auth.json');bases={n:read(E/(n+'-absent-final-live.json'))['baseUrl'] for n in ['native','reference']};auth['reference']='Basic '+base64.b64encode(b'admin:geoserver').decode();rows=[];schema_rows=[];trace=[];bodies=E/'final-absent-bodies';bodies.mkdir()
def call(product,path,method='GET',obj=None,who='admin'):
 headers={'Authorization':auth['reference'] if product=='reference' else auth[who],'Content-Type':'application/json'}
 req=urllib.request.Request(bases[product]+path,data=json.dumps(obj).encode() if obj is not None else None,headers=headers,method=method)
 try:
  with urllib.request.urlopen(req,timeout=30) as r:return r.status,dict(r.headers),r.read()
 except urllib.error.HTTPError as e:return e.code,dict(e.headers),e.read()
store='/rest/workspaces/ne/datastores/NaturalEarth.json'
status,_,b=call('reference',store);assert status==200;detail=json.loads(b)['dataStore'];parameters={x['@key']:x.get('$','') for x in detail['connectionParameters']['entry']}
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
files=[R/'packaging/sample-data/data/ne/natural_earth.gpkg',E/'reference-absent-final/data/data/ne/natural_earth.gpkg',S/'data/data/ne/natural_earth.gpkg'];before={str(p.relative_to(R)):sha(p) for p in files};assert len(set(before.values()))==1
def set_visibility(exposed):
 params=parameters|{'Expose primary keys':str(exposed).lower()}
 assert call('reference',store,'PUT',{'dataStore':{'name':'NaturalEarth','connectionParameters':params}})[0]==200
 assert call('native',store,'PUT',{'dataStore':{'name':'NaturalEarth','type':'GeoPackage','connectionParameters':{'exposePrimaryKeys':exposed}}})[0]==200
for phase,exposed in [('default',False)]:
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
  for selection in ['bounded','fid']:
   q={'SERVICE':'WFS','VERSION':version,'REQUEST':'GetFeature','TYPENAMES' if version=='2.0.0' else 'TYPENAME':'ne:populated_places','OUTPUTFORMAT':'application/json'}
   if selection=='fid':q['RESOURCEID' if version=='2.0.0' else 'FEATUREID']='populated_places.1'
   else:q['COUNT' if version=='2.0.0' else 'MAXFEATURES']='2'
   path='/wfs?'+urllib.parse.urlencode(q);pair={}
   for product in ['native','reference']:
    status,_,body=call(product,path);assert status==200,(product,phase,version,status);obj=json.loads(body);assert obj['type']=='FeatureCollection' and len(obj['features'])==(1 if selection=='fid' else 2)
    for feature in obj['features']:
     assert feature['id'].startswith('populated_places.') and ('fid' in feature['properties'])==exposed
     if selection=='fid':assert feature['id']=='populated_places.1'
     if exposed:assert str(feature['properties']['fid'])==feature['id'].split('.')[-1]
    pair[product]=[{'id':f['id'],'properties':f['properties'],'geometry':f['geometry']} for f in obj['features']]
    (bodies/(product+'-'+phase+'-'+version+'-'+selection+'.bin')).write_bytes(body)
   assert pair['native']==pair['reference'],(phase,version,selection)
   rows.append({'phase':phase,'version':version,'selection':selection,'exposed':exposed,'fidUnchanged':True,'featuresEqual':True})
  schemas={}
  for product in ['native','reference']:
   q={'SERVICE':'WFS','VERSION':version,'REQUEST':'DescribeFeatureType','TYPENAMES' if version=='2.0.0' else 'TYPENAME':'ne:populated_places'}
   status,_,body=call(product,'/wfs?'+urllib.parse.urlencode(q));assert status==200
   root=ET.fromstring(body);ns='{http://www.w3.org/2001/XMLSchema}'
   elements=root.findall('.//'+ns+'complexType//'+ns+'sequence/'+ns+'element')
   signature=[{'name':x.get('name'),'type':x.get('type','').split(':')[-1]} for x in elements]
   fields=[x['name'] for x in signature];assert ('fid' in fields)==exposed
   pk=[x for x in signature if x['name']=='fid'];assert pk==([{'name':'fid','type':'long'}] if exposed else [])
   assert signature and 'geom' in fields
   pk_declaration=[{'minOccurs':x.get('minOccurs','1'),'maxOccurs':x.get('maxOccurs','1'),'nillable':x.get('nillable','false'),'type':x.get('type','').split(':')[-1]} for x in elements if x.get('name')=='fid']
   assert pk_declaration==([{'minOccurs':'0','maxOccurs':'1','nillable':'true','type':'long'}] if exposed else []),(product,phase,version,pk_declaration)
   schemas[product]=signature
   (bodies/(product+'-'+phase+'-'+version+'-schema.bin')).write_bytes(body)
  schema_rows.append({'phase':phase,'version':version,'exposed':exposed,'pkVisibilityAndTypeEqual':True,'pkOccurrenceAndNillableEqual':True,'native':schemas['native'],'reference':schemas['reference'],'fullSchemaEqual':schemas['native']==schemas['reference']})
 (E/'final-absent-progress.json').write_text(json.dumps({'completedCases':rows,'completedSchemas':schema_rows,'nativeSha256':read(E/'artifact.json')['sha256']},indent=2)+'\n',encoding='utf-8',newline='\n')
 rows.append({'phase':phase,'readerDeniedWithoutMutation':True,'invalidBooleanWithoutMutation':True,'nonSecretViewOnly':True,'schemaVisibilityMatches':True})
after={str(p.relative_to(R)):sha(p) for p in files};assert before==after
(E/'final-absent-results.json').write_text(json.dumps({'pass':True,'cases':rows,'featurePairsEqual':6,'schemaChecks':6,'schemaComparisons':schema_rows,'schemaPolicy':'Primary-key existence and long type must match. Complete attribute ordering/other type parity is separately reported, not treated as a full schema pass.', 'nativeSha256':read(E/'artifact.json')['sha256'],'roleInvalidNoMutationPhases':1,'restartPreserved':False,'explicitParameterAbsent':True,'sourceFilesUnchanged':before,'operatingDataTouched':False},indent=2)+'\n');print('Absent default:6 feature pairs/6schemas/role-invalid state preserved PASS',flush=True)
