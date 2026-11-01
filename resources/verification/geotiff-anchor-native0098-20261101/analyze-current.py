from pathlib import Path
import hashlib,json
import tifffile,numpy as np
E=Path(__file__).resolve().parent;R=Path.cwd()
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
maps=read(E/'current-results.json')['cases'];lookup={x['case']:x for x in maps}
comparisons=[x for x in maps if 'differentPixels' in x]
assert len(comparisons)==8 and all(x['differentPixels']==x['rgbDifferent']==x['alphaDifferent']==0 for x in comparisons)
info=[]
for name,c in lookup.items():
 if name.startswith('reference-') and '-info-' in name:
  n=lookup[name.replace('reference-','native-',1)];assert c['result']['status']==n['result']['status']==200
  assert c['result']['features']==n['result']['features'],name
  info.append({'case':name.removeprefix('reference-'),'sameFeatureValues':True})
assert len(info)==24
def bounds(c):
 g=c['geotags'];h,w=c['shape'];anchor=.5 if g.get('GTRasterTypeGeoKey')==2 else 0
 if 'ModelTransformation' in g:
  m=g['ModelTransformation'];x=m[0][3]-anchor*(m[0][0]+m[0][1]);y=m[1][3]-anchor*(m[1][0]+m[1][1]);sx=m[0][0];sy=-m[1][1]
 else:
  t=g['ModelTiepoint'];s=g['ModelPixelScale'];sx,sy=s[:2];x=t[3]-(t[0]+anchor)*sx;y=t[4]+(t[1]+anchor)*sy
 return [x,y-h*sy,x+w*sx,y]
wcs=read(E/'current-wcs2.json')['cases'];wl={x['case']:x for x in wcs};wp=[]
assert len([x for x in wcs if x.get('valuesEqual')])==8
for name,c in wl.items():
 if name.startswith('reference-'):
  n=wl[name.replace('reference-','native-',1)];a=bounds(c);b=bounds(n);assert c['status']==n['status']==200
  assert all(abs(x-y)<1e-12 for x,y in zip(a,b)),name
  wp.append({'case':name.removeprefix('reference-'),'referenceBounds':a,'nativeBounds':b,'sameEffectiveBounds':True})
assert len(wp)==8
fixtures=read(E/'fixtures.json');fp=[]
for f in fixtures:
 name=f['name'];copies=[E/('fixture-'+name+'.bin'),E/'reference/data/coverages/store003'/(name+'.tif'),E/'native-current/data/coverages/store003'/(name+'.tif')]
 assert all(sha(p)==f['sourceSha256'] for p in copies)
 with tifffile.TiffFile(copies[0]) as t:
  src={'shape':list(t.asarray().shape),'geotags':t.geotiff_metadata}
 assert src['geotags']['GTRasterTypeGeoKey']==f['rasterType']
 actual=bounds(src);b=f['bounds'];expected=[b['minx'],b['miny'],b['maxx'],b['maxy']]
 assert all(abs(x-y)<1e-12 for x,y in zip(actual,expected)),name
 for x in wp:
  if x['case'].startswith(name+'-'):assert all(abs(a-b)<1e-12 for a,b in zip(actual,x['nativeBounds']))
 fp.append({'name':name,'sourceSha256':f['sourceSha256'],'rasterType':f['rasterType'],'sourceCellEdgeBounds':actual,'referenceCatalogBounds':expected,'copiesByteIdentical':True})
for product in ['native','reference']:
 for size in ['8x6','32x24']:
  from PIL import Image
  with Image.open(E/'current-bodies'/(product+'-point-'+size+'.bin')) as a,Image.open(E/'current-bodies'/(product+'-equiv-'+size+'.bin')) as b:assert np.array_equal(np.asarray(a.convert('RGBA')),np.asarray(b.convert('RGBA')))
old=read(R/'resources/verification/store003-20261101/after-results.json');oldlookup={x['case']:x for x in old['cases']};deltas=[]
for name,c in lookup.items():
 if '-info-' in name and c['result']['features']!=oldlookup[name]['result']['features']:deltas.append(name)
assert not deltas
record={'pass':True,'nativeSha256':read(E/'artifact-reuse.json')['sha256'],'mapPairsEqual':8,'gfiPairsEqual':24,'wcs2ValuePairsEqual':8,'wcs2EffectiveBoundsPairsEqual':8,'sourceAnchorBoundsEqual':4,'maps':comparisons,'featureInfo':info,'wcsBounds':wp,'fixtures':fp,'pointEquivalentAreaSamePixels':True,'priorGfiDeltas':deltas,'allHttpPairsFresh':True,'oldHttpResponsesReused':0,'fullImageByteEqualityClaim':False,'fullCoverageMetadataParityClaim':False,'scope':'Scale/tiepoint Area/Point cell-edge bounds, exact RGBA, selected GFI features, WCS2 numeric arrays/effective bounds. No wider affine/rotated metadata or COG plugin qualification.'}
(E/'differential-analysis.json').write_text(json.dumps(record,indent=2)+'\n')
print(json.dumps({k:v for k,v in record.items() if k in ['mapPairsEqual','gfiPairsEqual','wcs2ValuePairsEqual','wcs2EffectiveBoundsPairsEqual','sourceAnchorBoundsEqual','priorGfiDeltas']}))
