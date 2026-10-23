import json,base64,io
from pathlib import Path
from PIL import Image
root=Path(__file__).resolve().parent
follow=json.loads((root/'followup-complete.json').read_text())
isolated=json.loads((root/'raster-isolation.json').read_text())
result={'lineStyleBytesEqual':isolated['styles'][0]['style']['sha256']==isolated['styles'][1]['style']['sha256'],'cases':[]}
for p in follow['probes']+isolated['probes']:
    if 'map' not in p['responses'][0]:continue
    entry={'name':p['name'],'images':[]};images=[]
    for r in p['responses']:
        im=Image.open(io.BytesIO(base64.b64decode(r['map']['pngBase64']))).convert('RGBA');pixels=list(im.getdata());images.append(im)
        entry['images'].append({'kind':r['kind'],'paintedPixels':sum(x[3]>0 for x in pixels),'alphaCoveragePixels':sum(x[3] for x in pixels)/255,'alphaLevels':len(set(x[3] for x in pixels)),'nonzeroAlphaLevels':sorted(set(x[3] for x in pixels if x[3]))})
    visible=[Image.alpha_composite(Image.new('RGBA',im.size,'white'),im).convert('RGB') for im in images]
    entry['differentVisiblePixelsOnWhite']=sum(x!=y for x,y in zip(visible[0].getdata(),visible[1].getdata()))
    result['cases'].append(entry)
(root/'raster-analysis.json').write_text(json.dumps(result,indent=2),encoding='utf8')
print(json.dumps({'lineStyleBytesEqual':result['lineStyleBytesEqual'],'cases':[{'name':c['name'],'images':[{k:v for k,v in im.items() if k!='nonzeroAlphaLevels'} for im in c['images']],'visibleDifference':c['differentVisiblePixelsOnWhite']} for c in result['cases']]},indent=2))
