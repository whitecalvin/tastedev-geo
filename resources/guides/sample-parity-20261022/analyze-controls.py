import ast
import base64
import io
import json
from pathlib import Path
from PIL import Image

root=Path(__file__).resolve().parent
# Reuse the exact numeric/structural comparator without rerunning the matrix.
tree=ast.parse((root/'analyze.py').read_text(encoding='utf-8'))
scope={}
exec(compile(ast.Module(body=[n for n in tree.body if isinstance(n,ast.FunctionDef) and n.name=='difference'],type_ignores=[]),'comparison','exec'),scope)
rows=[]
for c in json.loads((root/'controls-after.json').read_text(encoding='utf-8')):
    if 'body' in c['native']:
        a=json.loads(c['native']['body']); b=json.loads(c['reference']['body'])
        for value in [a,b]:value['features'].sort(key=lambda f:str(f.get('id')))
        differences=scope['difference'](a,b)
        rows.append(dict(name=c['name'],count=len(a['features']),equal=not differences,differences=differences[:20]))
    else:
        a=Image.open(io.BytesIO(base64.b64decode(c['native']['pngBase64']))).convert('RGBA')
        b=Image.open(io.BytesIO(base64.b64decode(c['reference']['pngBase64']))).convert('RGBA')
        white=Image.new('RGBA',a.size,'white')
        pixels=[list(Image.alpha_composite(white,v).convert('RGB').getdata()) for v in [a,b]]
        count=sum(x!=y for x,y in zip(*pixels))
        alpha_count=sum(x!=y for x,y in zip(a.getchannel('A').getdata(),b.getchannel('A').getdata()))
        rows.append(dict(name=c['name'],map=True,size=a.size,differingPixels=count,alphaDifferingPixels=alpha_count,totalPixels=len(pixels[0]),exact=count==0 and alpha_count==0))
(root/'controls-analysis.json').write_text(json.dumps(rows,indent=2),encoding='utf-8')
for r in rows:print(r['name'],r.get('equal'),r.get('count'),r.get('differingPixels'),r.get('differences',[])[:1])
