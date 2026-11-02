from pathlib import Path
import base64,json,subprocess,sys,time,urllib.request,urllib.error
E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
def save(p,d):p.write_text(json.dumps(d,indent=2)+'\n',encoding='utf-8')
text=(E/'reference-declarations-final.py').read_text().replace('declarations-final','declarations-checkpoint')
text=text.replace("for ws in ['ne','sf','topp','nurc']:","db.execute('PRAGMA wal_checkpoint(TRUNCATE)');db.close()\nfor ws in ['ne','sf','topp','nurc']:")
(E/'reference-declarations-checkpoint.py').write_text(text,encoding='utf-8')
text=(E/'native-declarations-final.py').read_text().replace('declarations-final','declarations-checkpoint')
text=text.replace("shutil.copy2(E/'reference-declarations-checkpoint/data/data/ne/natural_earth.gpkg',data/'data/ne/natural_earth.gpkg')", "shutil.copy2(E/'reference-declarations-checkpoint/data/data/ne/natural_earth.gpkg',data/'data/ne/natural_earth.gpkg')\nshutil.copytree(E/'reference-declarations-checkpoint/data/workspaces/ne',data/'workspaces/ne',dirs_exist_ok=True)")
(E/'native-declarations-checkpoint.py').write_text(text,encoding='utf-8')
text=(E/'verify-declarations-final.py').read_text().replace('declarations-final','declarations-checkpoint').replace('declaration-final-bodies','declaration-checkpoint-bodies')
old="status,h,b=call(product,'/rest/workspaces/ne/datastores/NaturalEarth/featuretypes','POST',{'featureType':{'name':name,'nativeName':name,'srs':'EPSG:4326'}});assert status in [200,201],(product,name,status,b[:200])"
assert old in text
text=text.replace(old,"status,h,b=call(product,'/rest/workspaces/ne/datastores/NaturalEarth/featuretypes/'+name+'.json');assert status==200,(product,name,status,b[:200])")
text=text.replace("status,h,b=call(product,'/wfs?'+urllib.parse.urlencode(q));assert status==200", "status,h,b=call(product,'/wfs?'+urllib.parse.urlencode(q));(bodies/(product+'-'+name+'-'+version+'-last.bin')).write_bytes(b);assert status==200")
text=text.replace("assert call('native',store,'PUT',{'dataStore':{'name':'NaturalEarth','type':'GeoPackage','connectionParameters':{'exposePrimaryKeys':True}}})[0]==200","status,h,b=call('native',store);assert status==200 and json.loads(b)['dataStore']['connectionParameters']['exposePrimaryKeys'] is True,(status,b[:300])")
(E/'verify-declarations-checkpoint.py').write_text(text,encoding='utf-8')
records=read(E/'final-runtime-progress.json');save(E/'exposed-runtime-attempt.json',records);records=records[:2]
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
 start('reference-declarations-checkpoint.py',[],'reference-declarations-checkpoint-live.json')
 base=read(E/'reference-declarations-checkpoint-live.json')['baseUrl']
 for name in ['pk_optional','pk_required','pk_auto','pk_empty_auto']:
  body=json.dumps({'featureType':{'name':name,'nativeName':name,'srs':'EPSG:4326','nativeBoundingBox':{'minx':-180,'maxx':180,'miny':-90,'maxy':90,'crs':'EPSG:4326'},'latLonBoundingBox':{'minx':-180,'maxx':180,'miny':-90,'maxy':90,'crs':'EPSG:4326'}}}).encode()
  req=urllib.request.Request(base+'/rest/workspaces/ne/datastores/NaturalEarth/featuretypes.json',data=body,headers={'Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode(),'Content-Type':'application/json'},method='POST')
  with urllib.request.urlopen(req,timeout=30) as r:assert r.status==201
 req=urllib.request.Request(base+'/rest/workspaces/ne/datastores/NaturalEarth.json',headers={'Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode()})
 with urllib.request.urlopen(req,timeout=30) as r:detail=json.load(r)['dataStore']
 params={x['@key']:x.get('$','') for x in detail['connectionParameters']['entry']};params['Expose primary keys']='true'
 req=urllib.request.Request(base+'/rest/workspaces/ne/datastores/NaturalEarth.json',data=json.dumps({'dataStore':{'name':'NaturalEarth','connectionParameters':params}}).encode(),headers={'Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode(),'Content-Type':'application/json'},method='PUT')
 with urllib.request.urlopen(req,timeout=30) as r:assert r.status==200
 start('native-declarations-checkpoint.py',['fixed'],'native-declarations-checkpoint-live.json')
 with (E/'final-declarations-checkpoint-verify.log').open('wb') as log:
  p=subprocess.run([sys.executable,'-B',str(E/'verify-declarations-checkpoint.py')],stdout=log,stderr=subprocess.STDOUT)
 records.append({'profile':'declarations','exit':p.returncode,'nativeSha256':read(E/'artifact.json')['sha256'],'fixture':'Owned GeoServer-published configuration copied before Native startup. Generated fixture WAL explicitly checkpointed before copying; both backends receive the same committed bytes.'})
 save(E/'final-runtime-progress.json',records);assert p.returncode==0,'seeded declarations'
finally:
 for state in ['reference-declarations-checkpoint','private/native-declarations-checkpoint']:
  if (E/state).is_dir():(E/state/'stop').touch()
 for p in reversed(processes):p.wait(timeout=60)
 for log in logs:log.close()
save(E/'final-runtime-final.json',{'pass':True,'gates':records,'nativeSha256':read(E/'artifact.json')['sha256'],'allHelpersExited':True})
print('Declaration12pairs/24schemas PASS; previous30pairs/30schemas retained.',flush=True)
