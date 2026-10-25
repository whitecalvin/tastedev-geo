import json,base64,urllib.request,urllib.parse,urllib.error,sys,io,collections
from pathlib import Path
import numpy as np
from PIL import Image
r=Path(__file__).parent;sys.path.insert(0,str(r/'../../guides/legend-parity-20261024'));from semantic import difference
phase=sys.argv[1] if len(sys.argv)>1 else 'baseline';f=json.loads((r/'state/fixture.json').read_text());fixtures=json.loads((r/'fixtures.json').read_text());cases=[]
for style in fixtures['styles']:
 name=style['name'];base={'SERVICE':'WMS','VERSION':'1.1.1','REQUEST':'GetMap','LAYERS':'sf:cm_fixture','STYLES':name,'SRS':'EPSG:4326','BBOX':'0,0,16,4','WIDTH':'16','HEIGHT':'4','FORMAT':'image/png','TRANSPARENT':'true'}
 for w,h in [(16,4),(128,32)]:
  for t in ['true','false']:cases.append({'id':f'{name}/map/{w}/{t}','operation':'GetMap','query':{**base,'WIDTH':str(w),'HEIGHT':str(h),'TRANSPARENT':t}})
 for w,h,t in [(20,20,'true'),(32,24,'true'),(20,20,'false')]:
  q={**base,'REQUEST':'GetLegendGraphic','LAYER':'sf:cm_fixture','STYLE':name,'WIDTH':str(w),'HEIGHT':str(h),'TRANSPARENT':t};q.pop('LAYERS');q.pop('STYLES');cases.append({'id':f'{name}/legend/{w}/{t}','operation':'GetLegendGraphic','query':q})
 for cell in range(16):cases.append({'id':f'{name}/info/{cell}','operation':'GetFeatureInfo','query':{**base,'REQUEST':'GetFeatureInfo','QUERY_LAYERS':'sf:cm_fixture','INFO_FORMAT':'application/json','FEATURE_COUNT':'10','X':str(cell),'Y':'1'}})
for style in ['cm_ramp_mixed','cm_intervals_mixed','cm_values_mixed']:
 base={'SERVICE':'WMS','VERSION':'1.1.1','REQUEST':'GetMap','LAYERS':'sf:cm_nan_fixture','STYLES':style,'SRS':'EPSG:4326','BBOX':'0,0,2,4','WIDTH':'2','HEIGHT':'4','FORMAT':'image/png','TRANSPARENT':'true'}
 cases.append({'id':style+'/nan-map','operation':'GetMap','query':base})
 for cell in range(2):cases.append({'id':f'{style}/nan-info/{cell}','operation':'GetFeatureInfo','query':{**base,'REQUEST':'GetFeatureInfo','QUERY_LAYERS':'sf:cm_nan_fixture','INFO_FORMAT':'application/json','FEATURE_COUNT':'10','X':str(cell),'Y':'1'}})
if '--extra' in sys.argv:
 cases=[]
 for style in fixtures['styles']:
  for tag,crs,bbox in [('padded','EPSG:4326','-8,-4,24,8'),('outside','EPSG:4326','32,8,48,12'),('mercator','EPSG:3857','-51440.05350736098,-339805.5304087488,1832551.9061997384,785445.6400647747')]:
   cases.append({'id':'extra/'+style['name']+'/'+tag,'operation':'GetMap','query':{'SERVICE':'WMS','VERSION':'1.1.1','REQUEST':'GetMap','LAYERS':'sf:cm_fixture','STYLES':style['name'],'SRS':crs,'BBOX':bbox,'WIDTH':'586' if tag=='mercator' else '32','HEIGHT':'350' if tag=='mercator' else '12','FORMAT':'image/png','TRANSPARENT':'true'}})
reference={c['id']:c['reference'] for c in json.loads((r/'baseline-matrix.json').read_text())['cases']} if phase!='baseline' else {}
if phase!='extra-baseline' and (r/'extra-baseline-matrix.json').exists():reference.update({c['id']:c['reference'] for c in json.loads((r/'extra-baseline-matrix.json').read_text(encoding='utf-8'))['cases']})
rows=[];result={'phase':phase,'cases':[]}
for c in cases:
 for side,url,auth in [('native','http://127.0.0.1:18982/wms','Bearer '+f['nativeToken']),('reference','http://127.0.0.1:18983/geoserver/wms','Basic '+base64.b64encode(b'admin:geoserver').decode())]:
  if side=='reference' and c['id'] in reference:c[side]=reference[c['id']];continue
  req=urllib.request.Request(url+'?'+urllib.parse.urlencode(c['query']),headers={'Authorization':auth})
  try:response=urllib.request.urlopen(req,timeout=60)
  except urllib.error.HTTPError as e:response=e
  body=response.read();c[side]={'status':response.status,'contentType':response.headers.get('content-type',''),'body':base64.b64encode(body).decode()}
 a,b=[base64.b64decode(c[s]['body']) for s in ['native','reference']];row={'id':c['id'],'operation':c['operation'],'status':[c[s]['status'] for s in ['native','reference']],'types':[c[s]['contentType'] for s in ['native','reference']]}
 if all(c[s]['contentType'].startswith('image/') for s in ['native','reference']):
  aa,bb=[np.array(Image.open(io.BytesIO(x)).convert('RGBA')) for x in [a,b]];same=aa.shape==bb.shape;row.update(sizes=[list(aa.shape),list(bb.shape)],rgbPixels=int(np.any(aa[:,:,:3]!=bb[:,:,:3],axis=2).sum()) if same else -1,visibleRGBPixels=int((np.any(aa[:,:,:3]!=bb[:,:,:3],axis=2)&((aa[:,:,3]>0)|(bb[:,:,3]>0))).sum()) if same else -1,alphaPixels=int((aa[:,:,3]!=bb[:,:,3]).sum()) if same else -1);row['pass']=same and row['rgbPixels']==row['alphaPixels']==0
 elif all('json' in c[s]['contentType'] for s in ['native','reference']):
  row['differences']=difference(json.loads(a),json.loads(b));row['pass']=not row['differences']
 else:row.update(pass_=False,body=[x.decode(errors='replace')[:300] for x in [a,b]]);row['pass']=False
 rows.append(row);result['cases'].append(c)
 if len(rows)%20==0:(r/(phase+'-matrix.json')).write_text(json.dumps(result,indent=2),encoding='utf-8')
(r/(phase+'-matrix.json')).write_text(json.dumps(result,indent=2),encoding='utf-8');summary={'total':len(rows),'passed':sum(x['pass'] for x in rows),'byOperation':{k:{'total':sum(x['operation']==k for x in rows),'passed':sum(x['operation']==k and x['pass'] for x in rows)} for k in ['GetMap','GetLegendGraphic','GetFeatureInfo']}};(r/(phase+'-analysis.json')).write_text(json.dumps({'summary':summary,'rows':rows},indent=2),encoding='utf-8');print(json.dumps(summary));print(json.dumps([x for x in rows if not x['pass']][:10]))
