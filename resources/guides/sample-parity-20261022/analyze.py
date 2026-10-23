import base64
import io
import json
import math
from pathlib import Path
from PIL import Image

root = Path(__file__).resolve().parent
before = json.loads((root / 'baseline.json').read_text(encoding='utf-8'))
after = json.loads((root / 'after-local.json').read_text(encoding='utf-8'))
reference = {c['layer']: c for c in before['cases']}

def difference(a, b, path=''):
    if isinstance(a, (float, int)) and isinstance(b, (float, int)):
        # GeoServer JSON serializes projected coordinates with finite precision.
        tolerance = 0.001 if 'coordinates' in path else 0
        return [] if abs(a-b) <= tolerance else [dict(path=path, native=a, reference=b)]
    if type(a) != type(b):
        return [dict(path=path, native=a, reference=b)]
    if isinstance(a, dict):
        return sum((difference(a.get(k), b.get(k), f'{path}/{k}') for k in sorted(a.keys() | b.keys()) if k != 'timeStamp'), [])
    if isinstance(a, list):
        if len(a) != len(b):
            return [dict(path=path+'/length', native=len(a), reference=len(b))]
        return sum((difference(x, y, f'{path}/{i}') for i, (x,y) in enumerate(zip(a,b))), [])
    return [] if a == b else [dict(path=path, native=a, reference=b)]

rows=[]
for c in after['cases']:
    ref = reference[c['layer']]
    row=dict(layer=c['layer'], info=[])
    for n, g in zip(c['info'], [x for x in ref['info'] if x['kind']=='geoserver']):
        try:
            a=json.loads(n['response']['body']); b=json.loads(g['response']['body'])
            # Identity and properties are compared independently of feature ordering.
            a['features'].sort(key=lambda f: str(f.get('id')))
            b['features'].sort(key=lambda f: str(f.get('id')))
            diffs=difference(a,b)
            row['info'].append(dict(buffer=n['buffer'], native=len(a['features']), reference=len(b['features']), equal=not diffs, differences=diffs[:12]))
        except (ValueError, KeyError):
            row['info'].append(dict(buffer=n['buffer'], equal=False, nativeException=n['response']['body'][:500], referenceException=g['response']['body'][:500]))
    try:
        a=Image.open(io.BytesIO(base64.b64decode(c['maps'][0]['response']['body']))).convert('RGBA')
        b=Image.open(io.BytesIO(base64.b64decode(next(x for x in ref['maps'] if x['kind']=='geoserver')['response']['pngBase64']))).convert('RGBA')
        # Compare the visible result composited over white, ignoring invisible RGB.
        white=Image.new('RGBA', a.size, 'white')
        pa=list(Image.alpha_composite(white,a).convert('RGB').getdata())
        pb=list(Image.alpha_composite(white,b).convert('RGB').getdata())
        count=sum(x!=y for x,y in zip(pa,pb))
        alpha_count=sum(x!=y for x,y in zip(a.getchannel('A').getdata(),b.getchannel('A').getdata()))
        row['map']=dict(size=a.size, differingPixels=count, alphaDifferingPixels=alpha_count, totalPixels=len(pa), exact=count==0 and alpha_count==0)
    except Exception as e:
        row['map']=dict(error=str(e), native=c['maps'][0]['response']['body'][:250])
    rows.append(row)
(root/'analysis.json').write_text(json.dumps(rows,indent=2,ensure_ascii=False),encoding='utf-8')
for row in rows:
    print(row['layer'], 'info', [(i.get('native'),i.get('reference'),i['equal']) for i in row['info']], 'map',row['map'].get('differingPixels',row['map'].get('error')))
