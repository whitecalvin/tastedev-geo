from pathlib import Path
import subprocess,sys
E=Path(__file__).resolve().parent
text=(E/'seed-declarations.py').read_text(encoding='utf-8').replace('declarations-seeded','declarations-bounded').replace('declaration-seeded-bodies','declaration-bounded-bodies')
text=text.replace("body=json.dumps({'featureType':{'name':name,'nativeName':name,'srs':'EPSG:4326'}}).encode()", "body=json.dumps({'featureType':{'name':name,'nativeName':name,'srs':'EPSG:4326','nativeBoundingBox':{'minx':-180,'maxx':180,'miny':-90,'maxy':90,'crs':'EPSG:4326'},'latLonBoundingBox':{'minx':-180,'maxx':180,'miny':-90,'maxy':90,'crs':'EPSG:4326'}}}).encode()")
text=text.replace("save(E/'route-corrected-runtime-attempt.json',records)","save(E/'seeded-runtime-attempt.json',records)")
(E/'run-bounded-declarations.py').write_text(text,encoding='utf-8')
sys.exit(subprocess.call([sys.executable,'-B',str(E/'run-bounded-declarations.py')]))
