import json,base64,io,hashlib
import numpy as np
from pathlib import Path
from PIL import Image
r=Path(__file__).parent

def compare(left,right,phase):
 arrays=[np.asarray(Image.open(io.BytesIO(base64.b64decode(x['body']))).convert('RGBA')) for x in [left,right]];a,b=arrays;same=a.shape==b.shape
 return {'phase':phase,'sizes':[list(a.shape),list(b.shape)],'rgbPixels':int(np.any(a[:,:,:3]!=b[:,:,:3],axis=2).sum()) if same else -1,'alphaPixels':int((a[:,:,3]!=b[:,:,3]).sum()) if same else -1,'rgbaSha256':[hashlib.sha256(x.tobytes()).hexdigest() for x in arrays]}
d=json.loads((r/'colormap-browser.json').read_text(encoding='utf-8'));rows=[]
for phase in ['original','ramp','intervals','values','reverse-new']:
 frames=[next(v for v in d['frames'] if v['name']==side+' '+phase) for side in ['native','reference']]
 for kind in ['map','legend']:rows.append(compare(*[f[kind] for f in frames],phase+'/'+kind))
for kind in ['ramp','intervals','values']:
 values=[next(c['value'] for c in d['cases'] if c['name']==side+' info '+kind) for side in ['native','reference']];assert values[0]==values[1]
assert all(x['rgbPixels']==x['alphaPixels']==0 for x in rows);(r/'browser-pixel-comparison.json').write_text(json.dumps({'pass':True,'mapPairs':5,'legendPairs':5,'infoPairs':3,'rows':rows},indent=2),encoding='utf-8')
l=json.loads((r/'legend-browser.json').read_text(encoding='utf-8'));legacy=[]
for phase in ['default','original prefixed style','edited style','layer detail']:
 responses=[]
 for side in ['native','reference']:
  case=next(x for x in l['cases'] if x['name']==side+' '+phase);responses.append(next(x for x in l['responses'] if x['sha256']==case['sha256']))
 legacy.append(compare(*responses,phase))
assert all(x['rgbPixels']==x['alphaPixels']==0 for x in legacy);(r/'legend-browser-comparison.json').write_text(json.dumps({'pass':True,'pairs':4,'rows':legacy},indent=2),encoding='utf-8');print('ColorMap 5 map / 5 legend / 3 info pairs exact; legacy 4 legend pairs exact')
