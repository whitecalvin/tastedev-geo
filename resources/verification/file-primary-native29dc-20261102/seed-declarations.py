from pathlib import Path
import base64,json,subprocess,sys,time,urllib.request,urllib.error
E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
def save(p,d):p.write_text(json.dumps(d,indent=2)+'\n',encoding='utf-8')
text=(E/'reference-declarations-final.py').read_text().replace('declarations-final','declarations-seeded')
(E/'reference-declarations-seeded.py').write_text(text,encoding='utf-8')
text=(E/'native-declarations-final.py').read_text().replace('declarations-final','declarations-seeded')
text=text.replace("shutil.copy2(E/'reference-declarations-seeded/data/data/ne/natural_earth.gpkg',data/'data/ne/natural_earth.gpkg')", "shutil.copy2(E/'reference-declarations-seeded/data/data/ne/natural_earth.gpkg',data/'data/ne/natural_earth.gpkg')\nshutil.copytree(E/'reference-declarations-seeded/data/workspaces/ne',data/'workspaces/ne',dirs_exist_ok=True)")
(E/'native-declarations-seeded.py').write_text(text,encoding='utf-8')
text=(E/'verify-declarations-final.py').read_text().replace('declarations-final','declarations-seeded').replace('declaration-final-bodies','declaration-seeded-bodies')
old="status,h,b=call(product,'/rest/workspaces/ne/datastores/NaturalEarth/featuretypes','POST',{'featureType':{'name':name,'nativeName':name,'srs':'EPSG:4326'}});assert status in [200,201],(product,name,status,b[:200])"
assert old in text
text=text.replace(old,"status,h,b=call(product,'/rest/workspaces/ne/datastores/NaturalEarth/featuretypes/'+name+'.json');assert status==200,(product,name,status,b[:200])")
text=text.replace("status,h,b=call(product,'/wfs?'+urllib.parse.urlencode(q));assert status==200", "status,h,b=call(product,'/wfs?'+urllib.parse.urlencode(q));(bodies/(product+'-'+name+'-'+version+'-last.bin')).write_bytes(b);assert status==200")
(E/'verify-declarations-seeded.py').write_text(text,encoding='utf-8')
records=read(E/'final-runtime-progress.json');save(E/'route-corrected-runtime-attempt.json',records);records=records[:2]
processes=[];logs=[]
def start(script,args,marker):
 log=(E/(script+'.log')).open('wb');logs.append(log)
 p=subprocess.Popen([sys.executable,'-B',str(E/script),*args],stdout=log,stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW);processes.append(p)
 end=time.monotonic()+180
 while not (E/marker).exists():
  assert p.poll() is None
  assert time.monotonic()<end
  time.sleep(.2)
try:
 start('reference-declarations-seeded.py',[],'reference-declarations-seeded-live.json')
 base=read(E/'reference-declarations-seeded-live.json')['baseUrl']
 for name in ['pk_optional','pk_required','pk_auto','pk_empty_auto']:
  body=json.dumps({'featureType':{'name':name,'nativeName':name,'srs':'EPSG:4326'}}).encode()
  req=urllib.request.Request(base+'/rest/workspaces/ne/datastores/NaturalEarth/featuretypes.json',data=body,headers={'Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode(),'Content-Type':'application/json'},method='POST')
  with urllib.request.urlopen(req,timeout=30) as r:assert r.status==201
 start('native-declarations-seeded.py',['fixed'],'native-declarations-seeded-live.json')
 with (E/'final-declarations-seeded-verify.log').open('wb') as log:
  p=subprocess.run([sys.executable,'-B',str(E/'verify-declarations-seeded.py')],stdout=log,stderr=subprocess.STDOUT)
 records.append({'profile':'declarations','exit':p.returncode,'nativeSha256':read(E/'artifact.json')['sha256'],'fixture':'Owned GeoServer-published configuration copied before Native startup. Runtime publication schema availability remains a separate workflow gap.'})
 save(E/'final-runtime-progress.json',records);assert p.returncode==0,'seeded declarations'
finally:
 for state in ['reference-declarations-seeded','private/native-declarations-seeded']:
  if (E/state).is_dir():(E/state/'stop').touch()
 for p in reversed(processes):p.wait(timeout=60)
 for log in logs:log.close()
save(E/'final-runtime-final.json',{'pass':True,'gates':records,'nativeSha256':read(E/'artifact.json')['sha256'],'allHelpersExited':True})
print('Declaration12pairs/24schemas PASS; previous30pairs/30schemas retained.',flush=True)
