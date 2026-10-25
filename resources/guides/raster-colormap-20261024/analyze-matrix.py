import base64,collections,io,json,sys,xml.etree.ElementTree as ET
from pathlib import Path
import numpy as np
from PIL import Image
root=Path(__file__).parent
sys.path.insert(0,str(root/'../../guides/map-ui-isolation-20261024'))
from semantic import difference
phase=sys.argv[1] if len(sys.argv)>1 else 'baseline'
data=json.loads((root/f'{phase}-matrix.json').read_text(encoding='utf-8'));rows=[]
for c in data['cases']:
    bodies=[base64.b64decode(c[s]['body']) for s in ['native','reference']]
    types=[c[s]['contentType'] for s in ['native','reference']];row={'id':c['id'],'operation':c['operation'],'status':[c[s]['status'] for s in ['native','reference']]}
    if all(t.startswith('image/') for t in types):
        images=[np.array(Image.open(io.BytesIO(b)).convert('RGBA')) for b in bodies]
        same_size=images[0].shape==images[1].shape
        row['sizes']=[list(im.shape[:2]) for im in images]
        row['dominant']=[collections.Counter(map(tuple,im[im[:,:,3]>0].tolist())).most_common(1) for im in images]
        row['pixelExact']=same_size and bool(np.array_equal(images[0],images[1]))
        if c['operation']=='GetMap':
            row['rgbPixels']=int((np.any(images[0][:,:,:3]!=images[1][:,:,:3],axis=2)&((images[0][:,:,3]>0)|(images[1][:,:,3]>0))).sum()) if same_size else -1
            row['alphaPixels']=int((images[0][:,:,3]!=images[1][:,:,3]).sum()) if same_size else -1
            row['pass']=same_size and row['rgbPixels']==0 and row['alphaPixels']==0
        else:
            # Style interpretation contract: same dominant swatch color. Geometry/text layout is reported separately.
            row['pass']=bool(row['dominant'][0] and row['dominant'][1] and row['dominant'][0][0][0]==row['dominant'][1][0][0])
    elif all('json' in t for t in types):
        row['differences']=difference(*[json.loads(b) for b in bodies]);row['features']=[len(json.loads(b).get('features',[])) for b in bodies];row['pass']=not row['differences']
    else:
        codes=[]
        for b in bodies:
            try:codes.append([e.attrib.get('code') for e in ET.fromstring(b).iter() if e.tag.split('}')[-1] in ['ServiceException','Exception']])
            except ET.ParseError:codes.append([])
        row['exceptionCodes']=codes;row['pass']=bool(codes[0]) and codes[0]==codes[1]
    row['pass']=row['pass'] and row['status'][0]==row['status'][1];rows.append(row)
result={'phase':phase,'pass':all(r['pass'] for r in rows),'passed':sum(r['pass'] for r in rows),'total':len(rows),'legendPixelDifferences':[r['id'] for r in rows if r['operation']=='GetLegendGraphic' and r.get('pixelExact') is False],'rows':rows}
(root/f'{phase}-analysis.json').write_text(json.dumps(result,indent=2),encoding='utf-8');print(json.dumps({k:v for k,v in result.items() if k!='rows'}))
if phase!='baseline':assert result['pass']
