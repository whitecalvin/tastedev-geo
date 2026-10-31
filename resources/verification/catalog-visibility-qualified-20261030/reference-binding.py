from pathlib import Path
import json,hashlib,os
r=Path('/mnt/data/build/tastegeo-catalog-visibility-20261030');os.environ['TMPDIR']=str(r);sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
v={'version':json.loads((r/'version.json').read_text()),'artifacts':{},'dataFiles':{}}
for p in (r/'runtime').rglob('*'):
 if p.is_file() and (p.name=='start.jar' or p.suffix=='.war' or (p.name.startswith('gs-') and '2.27.1' in p.name)):v['artifacts'][str(p)]=sha(p)
for p in (r/'reference-data').rglob('*'):
 if p.is_file() and p.suffix.lower() in ['.gpkg','.tif','.sld']:v['dataFiles'][str(p.relative_to(r/'reference-data'))]=sha(p)
(r/'reference-binding.json').write_text(json.dumps(v,indent=2));print(json.dumps({'referenceArtifacts':len(v['artifacts']),'dataFiles':len(v['dataFiles'])}))
