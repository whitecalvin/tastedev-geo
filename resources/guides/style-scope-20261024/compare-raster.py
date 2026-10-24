import base64,io,json,sys
from pathlib import Path
import numpy as np
from PIL import Image
root=Path(__file__).parent
sys.path.insert(0,str(root/'../../guides/map-ui-isolation-20261024'))
from semantic import difference
data=json.loads((root/'raster-browser.json').read_text());rows=[]
assert data['status']=='PASS' and not data['errors']
for layer in ['sf:sfdem','nurc:Img_Sample']:
    frames=[next(f for f in data['frames'] if f['connection']==side and f['layer']==layer) for side in ['native','reference']]
    row={'layer':layer,'canvasNontransparentPixels':[f['canvasNontransparentPixels'] for f in frames]}
    for operation in ['GetMap','GetFeatureInfo']:
        pair=[next(r for r in reversed(f['responses']) if r['query']['REQUEST']==operation) for f in frames]
        bodies=[base64.b64decode(r['body']) for r in pair];current={'sameQuery':pair[0]['query']==pair[1]['query']};assert current['sameQuery']
        if operation=='GetMap':
            images=[np.array(Image.open(io.BytesIO(b)).convert('RGBA')) for b in bodies];assert images[0].shape==images[1].shape
            current.update(rgbPixels=int((np.any(images[0][:,:,:3]!=images[1][:,:,:3],axis=2)&((images[0][:,:,3]>0)|(images[1][:,:,3]>0))).sum()),alphaPixels=int((images[0][:,:,3]!=images[1][:,:,3]).sum()))
            assert current['rgbPixels']==current['alphaPixels']==0
        else:
            values=[json.loads(b) for b in bodies];current.update(differences=difference(*values),features=[len(v.get('features',[])) for v in values],properties=[[f.get('properties') for f in v.get('features',[])] for v in values]);assert not current['differences'] and current['features']==[1,1]
        row[operation]=current
    assert all(row['canvasNontransparentPixels']);rows.append(row)
(root/'raster-comparison-final.json').write_text(json.dumps({'pass':True,'pairs':4,'rows':rows},indent=2),encoding='utf-8');print('PASS: two positive raster map pairs and two value query pairs')
