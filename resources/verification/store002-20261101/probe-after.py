from pathlib import Path
import base64,hashlib,json,time,urllib.request,urllib.parse,urllib.error
E=Path(__file__).resolve().parent;deadline=time.monotonic()+180
while not all((E/(n+'-live.json')).exists() for n in ['native','reference']):assert time.monotonic()<deadline;time.sleep(.25)
bases={n:json.loads((E/(n+'-live.json')).read_text())['baseUrl'] for n in ['native','reference']};auth={'native':json.loads((E/'private/native-fixed/auth.json').read_text())['admin'],'reference':'Basic '+base64.b64encode(b'admin:geoserver').decode()};cases=[];(E/'after-bodies').mkdir()
for layer,field in [('sf:archsites','str1'),('topp:tasmania_roads','TYPE'),('ne:populated_places','name')]:
 for version in ['1.0.0','1.1.0','2.0.0']:
  for mode in ['first','fid','sort']:
   q={'SERVICE':'WFS','VERSION':version,'REQUEST':'GetFeature','TYPENAMES' if version=='2.0.0' else 'TYPENAME':layer,'OUTPUTFORMAT':'application/json','COUNT' if version=='2.0.0' else 'MAXFEATURES':3}
   if mode=='fid':q['RESOURCEID' if version=='2.0.0' else 'FEATUREID']=layer.split(':')[1]+'.1'
   if mode=='sort':q['SORTBY']=field+' A'
   row={'layer':layer,'version':version,'mode':mode,'request':'/wfs?'+urllib.parse.urlencode(q),'products':{}}
   for product,base in bases.items():
    req=urllib.request.Request(base+row['request'],headers={'Authorization':auth[product]})
    try:
     with urllib.request.urlopen(req,timeout=30) as r:status=r.status;body=r.read();mime=r.headers.get('Content-Type')
    except urllib.error.HTTPError as e:status=e.code;body=e.read();mime=e.headers.get('Content-Type')
    name=product+'-'+layer.replace(':','_')+'-'+version+'-'+mode+'.bin';(E/'after-bodies'/name).write_bytes(body);entry={'status':status,'mime':mime,'sha256':hashlib.sha256(body).hexdigest()}
    try:
     obj=json.loads(body);entry['features']=[{'id':f['id'],'properties':f['properties'],'geometry':f['geometry']} for f in obj.get('features',[])];entry['type']=obj.get('type')
    except ValueError:entry['exception']=body[:500].decode(errors='replace')
    row['products'][product]=entry
   n=row['products']['native'];r=row['products']['reference'];row['equal']=n['status']==r['status']==200 and n.get('type')==r.get('type')=='FeatureCollection' and n.get('features')==r.get('features');cases.append(row);(E/'after-progress.json').write_text(json.dumps(cases,indent=2)+'\n');print(layer,version,mode,n['status'],r['status'],row['equal'],flush=True)
(E/'after-results.json').write_text(json.dumps({'cases':cases,'count':len(cases),'equal':sum(c['equal'] for c in cases),'wholeFeatureComplete':False},indent=2)+'\n')
