"""Compare actual upstream frames captured by the owned Admin browser."""
import base64
import io
import json
from pathlib import Path
from PIL import Image
from semantic import difference

repo = Path(__file__).resolve().parents[3]
raw = repo / 'resources/verification/map-interaction-20261023'
results = []
for prefix in ['browser', 'browser-boundary', 'browser-arc']:
    source = raw / f'{prefix}-results.json'
    if not source.exists():
        continue
    data = json.loads(source.read_text('utf-8'))
    pairs = []
    for label in ['reset','zoom','pan','resize']:
        a,b = [next(c for c in data['cases'] if c['kind']==kind and c['label']==label)
               for kind in ['native','reference']]
        images = [Image.open(io.BytesIO(base64.b64decode(c['response']['pngBase64']))).convert('RGBA') for c in [a,b]]
        assert images[0].size == images[1].size
        pixels = list(zip(images[0].get_flattened_data(),images[1].get_flattened_data()))
        pairs.append({'label':label, 'sameQuery':a['query']==b['query'],
                      'visibleRGBPixels':sum(x[:3]!=y[:3] and bool(x[3] or y[3]) for x,y in pixels),
                      'alphaPixels':sum(x[3]!=y[3] for x,y in pixels)})
    info = [next(c for c in data['cases'] if c['kind']==kind and c['label']=='click') for kind in ['native','reference']]
    info_differences = difference(*[json.loads(c['response']['body']) for c in info])
    results.append({'prefix':prefix, 'interactionStatus':data['status'], 'interactionCases':len(data['cases']),
                    'pageErrors':data['errors'], 'mapPairs':pairs, 'sameFeatureInfoQuery':info[0]['query']==info[1]['query'],
                    'featureInfoIds':[c['ids'] for c in info], 'featureInfoDifferences':info_differences})
(raw/'browser-comparison.json').write_text(json.dumps(results,ensure_ascii=False,indent=2)+'\n','utf-8')
print(json.dumps(results,ensure_ascii=False))
