from pathlib import Path
import json,hashlib,math
E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text())
phases={};maps={}
for phase in ['before','after']:
 cases=read(E/(phase+'-results.json'))['cases'];lookup={c['case']:c for c in cases};comparisons=[c for c in cases if 'differentPixels' in c];info=[]
 for name,c in lookup.items():
  if name.startswith('reference-') and '-info-' in name:
   n=lookup[name.replace('reference-','native-',1)];info.append({'case':name.removeprefix('reference-'),'sameStatus':c['result']['status']==n['result']['status']==200,'sameFeatureValues':c['result'].get('features')==n['result'].get('features')})
 phases[phase]={'maps':comparisons,'featureInfo':info,'featureInfoDifferent':sum(not(x['sameStatus'] and x['sameFeatureValues']) for x in info)}
assert len(phases['after']['maps'])==8 and all(c['differentPixels']==0 for c in phases['after']['maps'])
assert len(phases['after']['featureInfo'])==24 and phases['after']['featureInfoDifferent']==0
assert next(c for c in phases['before']['maps'] if c['case']=='point-32-comparison')['differentPixels']==576

def bounds(entry):
 g=entry['geotags'];h,w=entry['shape'];anchor=.5 if g.get('GTRasterTypeGeoKey')==2 else 0
 if 'ModelTransformation' in g:
  m=g['ModelTransformation'];x=m[0][3]-anchor*(m[0][0]+m[0][1]);y=m[1][3]-anchor*(m[1][0]+m[1][1]);sx=m[0][0];sy=-m[1][1]
 else:
  t=g['ModelTiepoint'];s=g['ModelPixelScale'];sx,sy=s[:2];x=t[3]-(t[0]+anchor)*sx;y=t[4]+(t[1]+anchor)*sy
 return [x,y-h*sy,x+w*sx,y]
wcs={}
for phase in ['before','after']:
 cases=read(E/(phase+'-wcs2.json'))['cases'];lookup={c['case']:c for c in cases};pairs=[]
 for name,c in lookup.items():
  if name.startswith('reference-'):
   n=lookup[name.replace('reference-','native-',1)];x=bounds(c);y=bounds(n);pairs.append({'case':name.removeprefix('reference-'),'status200':c['status']==n['status']==200,'sameEffectiveBounds':all(abs(a-b)<1e-12 for a,b in zip(x,y)),'referenceBounds':x,'nativeBounds':y})
 values=[c for c in cases if 'valuesEqual' in c];assert len(values)==8 and all(c['valuesEqual'] for c in values)
 wcs[phase]={'pairs':pairs,'rawValuePairsEqual':8,'boundsDifferent':sum(not c['sameEffectiveBounds'] for c in pairs)}
assert wcs['before']['boundsDifferent']==2 and wcs['after']['boundsDifferent']==0
# Reused oracle files must still be byte-identical, even when native results changed.
reused={}
for old,new in [('before-bodies','after-bodies'),('before-wcs2-bodies','after-wcs2-bodies')]:
 for p in (E/old).glob('reference-*.bin'):
  q=E/new/p.name;assert p.read_bytes()==q.read_bytes();reused[str(q.relative_to(E))]=hashlib.sha256(p.read_bytes()).hexdigest()
for fixture in read(E/'fixtures.json'):
 for state in ['reference','native-before','native-after']:
  p=E/state/'data/coverages/store003'/(fixture['name']+'.tif');assert hashlib.sha256(p.read_bytes()).hexdigest()==fixture['sourceSha256']
result={'pass':True,'maps':phases,'wcs':wcs,'referenceResponsesReused':reused,'referenceReuseCount':len(reused),'fixtureCopiesByteIdentical':True,'fullImageByteEqualityClaim':False,'fullCoverageMetadataParityClaim':False,'scope':'RGBA pixel equality, numeric feature arrays and WCS2 samples/effective grid bounds. Reference GDAL_NODATA integer-string warnings and WCS1 legacy adapter absence are diagnostic, not raster success.'}
(E/'differential-analysis.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps({'mapsEqual':8,'gfiEqual':24,'beforeGfiDifferent':phases['before']['featureInfoDifferent'],'wcsValuesEqual':8,'wcsBoundsEqual':8,'oracleReuse':len(reused)}))
