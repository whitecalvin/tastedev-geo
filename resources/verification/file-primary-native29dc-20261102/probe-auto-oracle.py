from pathlib import Path
import base64,hashlib,json,time,urllib.request,urllib.error,urllib.parse,xml.etree.ElementTree as ET
R=Path.cwd();E=Path(__file__).resolve().parent;S=E/'private/native-fixed';read=lambda p:json.loads(p.read_text(encoding='utf-8'));auth=read(S/'auth.json');bases={n:read(E/(n+'-auto-oracle-live.json'))['baseUrl'] for n in ['reference']};auth['reference']='Basic '+base64.b64encode(b'admin:geoserver').decode();rows=[];schema_rows=[];trace=[];bodies=E/'auto-oracle-bodies';bodies.mkdir(exist_ok=True)
def call(product,path,method='GET',obj=None,who='admin'):
 headers={'Authorization':auth['reference'] if product=='reference' else auth[who],'Content-Type':'application/json'}
 req=urllib.request.Request(bases[product]+path,data=json.dumps(obj).encode() if obj is not None else None,headers=headers,method=method)
 try:
  with urllib.request.urlopen(req,timeout=30) as r:return r.status,dict(r.headers),r.read()
 except urllib.error.HTTPError as e:return e.code,dict(e.headers),e.read()
store='/rest/workspaces/ne/datastores/NaturalEarth.json'
status,h,b=call('reference',store);assert status==200
params={x['@key']:x.get('$','') for x in json.loads(b)['dataStore']['connectionParameters']['entry']};params['Expose primary keys']='true'
assert call('reference',store,'PUT',{'dataStore':{'name':'NaturalEarth','connectionParameters':params}})[0]==200
rows=[]
try:
 for name in ['pk_optional','pk_required','pk_auto','pk_empty_auto']:
  status,h,b=call('reference','/rest/workspaces/ne/datastores/NaturalEarth/featuretypes','POST',{'featureType':{'name':name,'nativeName':name,'srs':'EPSG:4326'}});assert status in [200,201],(name,status,b[:200])
  status,h,b=call('reference','/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=DescribeFeatureType&TYPENAMES=ne:'+name);assert status==200
  (bodies/(name+'.bin')).write_bytes(b);pk=[x.attrib for x in ET.fromstring(b).iter() if x.tag.endswith('}element') and x.get('name')=='fid'];rows.append({'table':name,'pk':pk})
 (E/'reference-auto-oracle-results.json').write_text(json.dumps({'cases':rows,'scope':'Actual fixed3.x exposed PK attributes with/without explicitly declared NOT NULL; new owned GPKG only.'},indent=2)+'\n');print(json.dumps(rows),flush=True)
finally:(E/'reference-auto-oracle/stop').touch()
