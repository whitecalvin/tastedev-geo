import base64, io, json
from pathlib import Path
import numpy as np
from PIL import Image
from semantic import difference
root=Path(__file__).parent
data=json.loads((root/'parity-browser.json').read_text(encoding='utf-8'))
resumed=json.loads((root/'resume-browser.json').read_text(encoding='utf-8'))
for fresh in resumed['frames']:
    current=next((f for f in data['frames'] if f['connection']==fresh['connection'] and f['action']==fresh['action']),None)
    if current is None:data['frames'].append(fresh)
    else:
        kinds={r['query']['REQUEST'] for r in fresh['responses']}
        current['responses']=[r for r in current['responses'] if r['query']['REQUEST'] not in kinds]+fresh['responses']
rows=[]
for action in ['reset','zoom','pan','boundary','style','raster','narrow','raster-positive']:
    sides=[next(f for f in data['frames'] if f['connection']==side and f['action']==action)['responses'] for side in ['native','reference']]
    for request in ['GetMap','GetFeatureInfo']:
        pair=[next((r for r in reversed(side) if r['query'].get('REQUEST')==request),None) for side in sides]
        row={'action':action,'request':request}
        if not all(pair):
            row['pass']=False; row['reason']='missing actual browser response';rows.append(row);continue
        row['sameQuery']=pair[0]['query']==pair[1]['query']
        bodies=[base64.b64decode(r['body']) for r in pair]
        if request=='GetMap':
            images=[np.array(Image.open(io.BytesIO(body)).convert('RGBA')) for body in bodies]
            if images[0].shape==images[1].shape:
                rgb=np.any(images[0][:,:,:3]!=images[1][:,:,:3],axis=2)&((images[0][:,:,3]>0)|(images[1][:,:,3]>0))
                alpha=images[0][:,:,3]!=images[1][:,:,3]
                row.update(rgbPixels=int(rgb.sum()),alphaPixels=int(alpha.sum()),nontransparentPixels=[int((image[:,:,3]>0).sum()) for image in images])
                row['pass']=row['sameQuery'] and not rgb.any() and not alpha.any()
            else: row['pass']=False;row['reason']='image sizes differ'
        else:
            try: parsed=[json.loads(body) for body in bodies]
            except (ValueError,UnicodeDecodeError):
                row.update({'pass':False,'reason':'non-JSON feature response','prefixes':[body[:280].decode('utf-8',errors='replace') for body in bodies]});rows.append(row);continue
            row['features']=[len(p.get('features',[])) for p in parsed]
            row['semanticEqual']=not difference(parsed[0],parsed[1]);row['pass']=row['sameQuery'] and row['semanticEqual']
        if not row['sameQuery']:row['queries']=[r['query'] for r in pair]
        rows.append(row)
(root/'browser-parity.json').write_text(json.dumps({'pass':all(r['pass'] for r in rows),'rows':rows},indent=2),encoding='utf-8')
print(json.dumps(rows,ensure_ascii=False,indent=2))
