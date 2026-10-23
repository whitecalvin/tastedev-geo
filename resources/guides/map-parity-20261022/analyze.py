import json,base64,io,hashlib
from pathlib import Path
from PIL import Image,ImageChops,ImageDraw
root=Path(__file__).resolve().parent
data=json.loads((root/'live-comparison.json').read_text())
report={'cases':[],'styleBytesEqual':data['metadata'][0]['requests']['/rest/workspaces/ne/styles/boundary_lines.sld']['sha256']==data['metadata'][1]['requests']['/rest/workspaces/ne/styles/boundary_lines.sld']['sha256']}
for case in data['cases']:
    images=[];entry={'name':case['name'],'maps':[],'info':[]}
    for response in case['responses']:
        image=Image.open(io.BytesIO(base64.b64decode(response['map']['pngBase64']))).convert('RGBA')
        image.save(root/(case['name']+'-'+response['kind']+'.png'))
        images.append(image)
        entry['maps'].append({'kind':response['kind'],'size':image.size,'paintedPixels':sum(p[3]>0 for p in image.getdata()),'rgbaSha256':hashlib.sha256(image.tobytes()).hexdigest()})
        info=json.loads(response['info']['body'])
        entry['info'].append({'kind':response['kind'],'numberReturned':info.get('numberReturned'),'crs':info.get('crs'),'features':[{'id':f['id'],'properties':f['properties'],'geometry_name':f.get('geometry_name')} for f in info['features']]})
    a,b=images
    entry['differentRgbaPixels']=sum(x!=y for x,y in zip(a.getdata(),b.getdata()))
    entry['differentAlphaPixels']=sum(x[3]!=y[3] for x,y in zip(a.getdata(),b.getdata()))
    visible=[Image.alpha_composite(Image.new('RGBA',im.size,'white'),im).convert('RGB') for im in images]
    entry['differentVisiblePixelsOnWhite']=sum(x!=y for x,y in zip(visible[0].getdata(),visible[1].getdata()))
    if case['name']=='korea-overview':
        panel=Image.new('RGB',(1920,630),'white');draw=ImageDraw.Draw(panel)
        draw.text((12,8),'TASTEGEO 0.2.21 - identical BBOX/style',fill='black');draw.text((972,8),'GeoServer 2.27.1 - identical BBOX/style',fill='black')
        panel.paste(visible[0],(0,30));panel.paste(visible[1],(960,30));panel.save(root/'korea-side-by-side.png')
    report['cases'].append(entry)
(root/'analysis.json').write_text(json.dumps(report,indent=2,ensure_ascii=False),encoding='utf8')
follow=json.loads((root/'followup-complete.json').read_text())
source=[json.loads(m['wfsAll']['body']) for m in follow['metadata']]
features=[{f['id']:f for f in s['features']} for s in source]
comparison={'counts':[len(f) for f in features],'sameIds':features[0].keys()==features[1].keys(),'geometryStructureMismatches':0,'propertyMismatches':[],'maxCoordinateDelta':0,'coordinateValuesCompared':0}
def coordinates(a,b):
    if isinstance(a,list) and isinstance(b,list):
        if len(a)!=len(b):comparison['geometryStructureMismatches']+=1;return
        for x,y in zip(a,b):coordinates(x,y)
    else:
        comparison['coordinateValuesCompared']+=1
        comparison['maxCoordinateDelta']=max(comparison['maxCoordinateDelta'],abs(a-b))
for key,a in features[0].items():
    b=features[1].get(key)
    if not b:continue
    coordinates(a['geometry']['coordinates'],b['geometry']['coordinates'])
    props={k:v for k,v in a['properties'].items() if k!='fid'}
    if props!=b['properties']:comparison['propertyMismatches'].append(key)
report['fullWfsComparison']=comparison
report['followup']=[{'name':p['name'],'results':[{'kind':r['kind'],'ids':[f['id'] for f in json.loads(r['info']['body'])['features']]} for r in p['responses']]} for p in follow['probes'] if 'info' in p['responses'][0]]
(root/'analysis.json').write_text(json.dumps(report,indent=2,ensure_ascii=False),encoding='utf8')
print(json.dumps({'maps':[{'name':x['name'],'visibleDifference':x['differentVisiblePixelsOnWhite'],'alphaDifference':x['differentAlphaPixels']} for x in report['cases']],'wfs':comparison,'followup':report['followup']},indent=2,ensure_ascii=False))
