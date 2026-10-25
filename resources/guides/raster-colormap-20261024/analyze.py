import base64
import io
import json
import sys
import xml.etree.ElementTree as ET
from pathlib import Path
from PIL import Image, ImageChops
import numpy as np
from semantic import difference

repo = Path(__file__).resolve().parents[3]
root = repo / 'resources/verification/raster-colormap-20261024'
data = json.loads((root / 'responses.json').read_text('utf-8'))
def image(response):
    return Image.open(io.BytesIO(base64.b64decode(response['pngBase64']))).convert('RGBA')


def metrics(a, b):
    if a.size != b.size:
        return {'exact': False, 'sizeMismatch': [a.size, b.size]}
    aa, bb = np.asarray(a), np.asarray(b)
    visible = (aa[:,:,3] != 0) | (bb[:,:,3] != 0)
    rgb = int(np.count_nonzero(np.any(aa[:,:,:3] != bb[:,:,:3], axis=2) & visible))
    alpha = int(np.count_nonzero(aa[:,:,3] != bb[:,:,3]))
    return {'exact': rgb == alpha == 0, 'visibleRGBPixels': rgb, 'alphaPixels': alpha,
            'fullRGBAPixels': int(np.count_nonzero(np.any(aa != bb, axis=2)))}



rows = []
for e in data['entries']:
    row = {k: e[k] for k in ('id', 'name', 'category', 'query')}
    a = e.get('expectedReference') if e.get('referenceOnly') else e.get('native')
    b = e['reference']
    if 'pngBase64' in a and 'pngBase64' in b:
        row.update(metrics(image(a), image(b)))
    elif e['category'].endswith('GetFeatureInfo'):
        try:
            actual, expected = [json.loads(x['body']) for x in (a, b)]
            for obj in (actual, expected):
                obj.get('features', []).sort(key=lambda f: str(f.get('id')))
            differences = difference(actual, expected)
            row.update(exact=not differences, differences=differences[:12])
        except Exception as error:
            row.update(exact=False, error=str(error), actual=a, reference=b)
            try:
                reports = [ET.fromstring(x['body']) for x in (a,b)]
                exceptions = [[n for n in report.iter() if n.tag.split('}')[-1]=='ServiceException'] for report in reports]
                if all(exceptions):
                    row.update(responseKind='WMS-exception', bothRejected=a['status']==b['status'],
                        exceptionCodes=[[n.get('code','') for n in nodes] for nodes in exceptions])
            except (ET.ParseError, KeyError):
                pass
    else:
        row.update(exact=False, actual=a, reference=b)
    rows.append(row)
summary = {'total': len(rows), 'exact': sum(x.get('exact', False) for x in rows),
           'bothRejectedExceptionCases': sum(r.get('bothRejected',False) for r in rows),
           'categories': {c: {'total': sum(r['category'] == c for r in rows),
                              'exact': sum(r['category'] == c and r.get('exact', False) for r in rows)}
                          for c in sorted({x['category'] for x in rows})}}
known_projection_errors = {'baseline-info-34', 'baseline-info-35', 'baseline-info-36', 'baseline-info-37',
                           'info-17-wide', 'info-17-portrait', 'info-18-wide', 'info-18-portrait'}
product_rows = [r for r in rows if r['category'] != 'reference-environment-control'
                and not (r['id'] in known_projection_errors and r.get('bothRejected'))]
summary['productValidCases'] = len(product_rows)
summary['productExactCases'] = sum(r.get('exact',False) for r in product_rows)
summary['parityStatus'] = 'PASS' if all(r.get('exact') for r in product_rows) else 'OPEN'
preserved = json.loads((Path(__file__).parent / 'preserved-green-cases.json').read_text('utf-8'))
by_id = {row['id']: row for row in rows}
responses_by_id = {entry['id']: entry for entry in data['entries']}
preservation_failures = []
for expected in preserved['cases']:
    row = by_id.get(expected['id'])
    response = responses_by_id.get(expected['id'], {}).get('native', {})
    if not row or not row.get('exact') or response.get('requestSha256') != expected['requestSha256']:
        preservation_failures.append(expected['id'])
summary['preservationCases'] = len(preserved['cases'])
summary['preservationFailures'] = preservation_failures
summary['preservationStatus'] = 'FAIL' if preservation_failures else 'PASS'
(root / 'analysis.json').write_text(json.dumps({'summary': summary, 'rows': rows}, ensure_ascii=False, indent=2) + '\n', 'utf-8')
print(json.dumps(summary))
for row in rows:
    if not row.get('exact'):
        print(row['id'], row['name'], {k: v for k, v in row.items() if k not in ('query', 'actual', 'reference', 'id', 'name')})
if '--strict' in sys.argv and any(not r.get('exact') for r in rows):
    sys.exit(1)
if '--product-strict' in sys.argv and summary['parityStatus'] != 'PASS':
    sys.exit(1)
if '--preservation-strict' in sys.argv and preservation_failures:
    sys.exit(1)
