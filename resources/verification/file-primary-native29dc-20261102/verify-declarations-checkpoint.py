from pathlib import Path
import base64,hashlib,json,time,urllib.request,urllib.error,urllib.parse,xml.etree.ElementTree as ET
R=Path.cwd();E=Path(__file__).resolve().parent;S=E/'private/native-declarations-checkpoint';read=lambda p:json.loads(p.read_text(encoding='utf-8'));auth=read(S/'auth.json');bases={n:read(E/(n+'-declarations-checkpoint-live.json'))['baseUrl'] for n in ['native','reference']};auth['reference']='Basic '+base64.b64encode(b'admin:geoserver').decode();rows=[];schema_rows=[];trace=[];bodies=E/'declaration-checkpoint-bodies';bodies.mkdir()
def call(product,path,method='GET',obj=None,who='admin'):
 headers={'Authorization':auth['reference'] if product=='reference' else auth[who],'Content-Type':'application/json'}
 req=urllib.request.Request(bases[product]+path,data=json.dumps(obj).encode() if obj is not None else None,headers=headers,method=method)
 try:
  with urllib.request.urlopen(req,timeout=30) as r:return r.status,dict(r.headers),r.read()
 except urllib.error.HTTPError as e:return e.code,dict(e.headers),e.read()
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
source_files=[R/'packaging/sample-data/data/ne/natural_earth.gpkg',E/'reference-declarations-checkpoint/data/data/ne/natural_earth.gpkg',S/'data/data/ne/natural_earth.gpkg']
source_before={str(p.relative_to(R)):sha(p) for p in source_files}
assert source_before[str(source_files[1].relative_to(R))]==source_before[str(source_files[2].relative_to(R))]
store='/rest/workspaces/ne/datastores/NaturalEarth.json'
status,h,b=call('reference',store);assert status==200
params={x['@key']:x.get('$','') for x in json.loads(b)['dataStore']['connectionParameters']['entry']};params['Expose primary keys']='true'
assert call('reference',store,'PUT',{'dataStore':{'name':'NaturalEarth','connectionParameters':params}})[0]==200
status,h,b=call('native',store);assert status==200 and json.loads(b)['dataStore']['connectionParameters']['exposePrimaryKeys'] is True,(status,b[:300])
results=[];schema_checks=[]
for name,optional in [('pk_optional',True),('pk_required',False),('pk_auto',True),('pk_empty_auto',True)]:
 for product in ['native','reference']:
  status,h,b=call(product,'/rest/workspaces/ne/datastores/NaturalEarth/featuretypes/'+name+'.json');assert status==200,(product,name,status,b[:200])
 for version in ['1.0.0','1.1.0','2.0.0']:
  values={}
  for product in ['native','reference']:
   q={'SERVICE':'WFS','VERSION':version,'REQUEST':'DescribeFeatureType','TYPENAMES' if version=='2.0.0' else 'TYPENAME':'ne:'+name}
   status,h,b=call(product,'/wfs?'+urllib.parse.urlencode(q));(bodies/(product+'-'+name+'-'+version+'-last.bin')).write_bytes(b);assert status==200
   pk=[{'type':e.get('type','').split(':')[-1],'minOccurs':e.get('minOccurs','1'),'maxOccurs':e.get('maxOccurs','1'),'nillable':e.get('nillable','false')} for e in ET.fromstring(b).iter() if e.tag.endswith('}element') and e.get('name')=='fid']
   expected={'type':'long','minOccurs':'0' if optional else '1','maxOccurs':'1','nillable':'true' if optional else 'false'};assert pk==[expected],(product,name,version,pk)
   (bodies/(product+'-'+name+'-'+version+'-schema.bin')).write_bytes(b);schema_checks.append({'product':product,'table':name,'version':version,'declaration':expected,'matches':True})
   q.update(REQUEST='GetFeature',OUTPUTFORMAT='application/json');q['RESOURCEID' if version=='2.0.0' else 'FEATUREID']=name+'.1'
   status,h,b=call(product,'/wfs?'+urllib.parse.urlencode(q));(bodies/(product+'-'+name+'-'+version+'-last.bin')).write_bytes(b);assert status==200
   fs=json.loads(b)['features'];assert len(fs)==(0 if name=='pk_empty_auto' else 1)
   if fs:assert fs[0]['id']==name+'.1' and fs[0]['properties']['fid']==1
   values[product]=[{'id':f['id'],'properties':f['properties'],'geometry':f['geometry']} for f in fs]
   (bodies/(product+'-'+name+'-'+version+'-fid.bin')).write_bytes(b)
  assert values['native']==values['reference'];results.append({'table':name,'version':version,'featuresEqual':True})
assert source_before=={str(p.relative_to(R)):sha(p) for p in source_files}
(E/'final-declaration-results.json').write_text(json.dumps({'pass':True,'featurePairsEqual':12,'schemaChecks':24,'cases':results,'schemas':schema_checks,'nativeSha256':read(E/'artifact.json')['sha256'],'sourceFilesUnchanged':source_before,'scope':'Actual fixed3.x and current Native; implicit and explicit NOT NULL keys in owned generated tables only.'},indent=2)+'\n',encoding='utf-8')
print('Implicit/explicit/AUTOINCREMENT/empty:12 FID pairs/24 schema responses PASS',flush=True)
