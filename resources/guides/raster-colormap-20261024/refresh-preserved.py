import json,urllib.request,urllib.parse,urllib.error,base64,io,hashlib
from pathlib import Path
from PIL import Image
import numpy as np
r=Path(__file__).parent;f=json.loads((r/'state/fixture.json').read_text(encoding='utf-8'))
d=json.loads((r/'extended.json').read_text(encoding='utf-8'));rows=[]
for c in d['cases']:
 req=urllib.request.Request('http://127.0.0.1:18982/wms?'+urllib.parse.urlencode(c['query']),headers={'Authorization':'Bearer '+f['nativeToken']})
 try: response=urllib.request.urlopen(req)
 except urllib.error.HTTPError as e: response=e
 body=response.read();c['native']={'status':response.status,'contentType':response.headers.get('content-type'),'body':base64.b64encode(body).decode()}
 a,b=[base64.b64decode(c[s]['body']) for s in ['native','reference']];row={'id':c['id'],'query':c['query'],'statuses':[c[s].get('status',200) for s in ['native','reference']]}
 if c['reference']['contentType'].startswith('image/'):
  aa,bb=[np.array(Image.open(io.BytesIO(x)).convert('RGBA')) for x in [a,b]];same=aa.shape==bb.shape;row.update(sizes=[list(aa.shape),list(bb.shape)],rgbPixels=int(np.any(aa[:,:,:3]!=bb[:,:,:3],axis=2).sum()) if same else -1,alphaPixels=int((aa[:,:,3]!=bb[:,:,3]).sum()) if same else -1,rgbaSha256=[hashlib.sha256(x.tobytes()).hexdigest() for x in [aa,bb]]);row['pass']=same and row['rgbPixels']==row['alphaPixels']==0
 else:
  import xml.etree.ElementTree as ET
  codes=[[x.attrib.get('code') for x in ET.fromstring(v).iter() if x.tag.endswith('ServiceException')] for v in [a,b]];row['exceptionCodes']=codes;row['pass']=row['statuses'][0]==row['statuses'][1] and codes[0]==codes[1]
 rows.append(row)
(r/'preserved-legends.json').write_text(json.dumps(d,ensure_ascii=False,indent=2),encoding='utf-8');result={'pass':all(x['pass'] for x in rows),'images':sum('sizes' in x for x in rows),'exceptions':sum('exceptionCodes' in x for x in rows),'rows':rows};(r/'preserved-legend-analysis.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8');print({k:v for k,v in result.items() if k!='rows'});print([x for x in rows if not x['pass']]);assert result['pass']
# Refresh native contracts, reusing identical native legend requests and immutable reference responses.
m=json.loads((r/'../../guides/style-scope-20261024/final-matrix.json').read_text(encoding='utf-8'));lookup={json.dumps(c['query'],sort_keys=True):c['native'] for c in d['cases']}
for c in m['cases']:
 key=json.dumps(c['query'],sort_keys=True)
 if key in lookup: c['native']=lookup[key];continue
 req=urllib.request.Request('http://127.0.0.1:18982/wms?'+urllib.parse.urlencode(c['query']),headers={'Authorization':'Bearer '+f['nativeToken']})
 try: response=urllib.request.urlopen(req)
 except urllib.error.HTTPError as e: response=e
 c['native']={'status':response.status,'contentType':response.headers.get('content-type'),'body':base64.b64encode(response.read()).decode()}
(r/'preserved-style48-matrix.json').write_text(json.dumps(m,ensure_ascii=False,indent=2),encoding='utf-8')
