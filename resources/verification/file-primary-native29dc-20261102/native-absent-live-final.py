from pathlib import Path
import hashlib,json,os,shutil,socket,subprocess,time,uuid,urllib.request,sys
R=Path.cwd();E=Path(__file__).resolve().parent;S=E/'private'/('native-absent-final' if len(sys.argv)>1 else 'native');S.mkdir(parents=True);data=S/'data';shutil.copytree(R/'packaging/sample-data',data)
import xml.etree.ElementTree as ET
config=data/'workspaces/ne/NaturalEarth/datastore.xml';tree=ET.parse(config);removed=0
for parent in tree.getroot().iter():
 for child in list(parent):
  if child.tag=='entry' and child.get('key','').lower() in ['expose primary keys','exposeprimarykeys']:
   parent.remove(child);removed+=1
assert not [x for x in tree.getroot().iter('entry') if 'expose' in x.get('key','').lower()]
tree.write(config,encoding='utf-8',xml_declaration=True)

(E/'native-absent-final-config.json').write_text(json.dumps({'explicitEntriesBefore':removed,'explicitEntriesAfter':0,'scope':'Only new owned fixture config; source sample not changed.'})+'\n')

a=json.loads((E/('artifact.json' if len(sys.argv)>1 else 'artifact-reuse.json')).read_text());exe=R/a['path'];assert hashlib.sha256(exe.read_bytes()).hexdigest()==a['sha256']
with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
token=uuid.uuid4().hex;reader=uuid.uuid4().hex;env={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','PG','POSTGIS'))};env.update(GEOSERVER_DATA_DIR=str(data),GEOSERVER_RS_STATE_PATH=str(S/'state.json'),GEOSERVER_RS_LISTEN_ADDRESS=f'127.0.0.1:{port}',GEOSERVER_RS_ADMIN_BEARER_TOKEN=token,GEOSERVER_RS_BEARER_TOKEN=reader,GEOSERVER_RS_WATCH_DATA_DIR='false');base=f'http://127.0.0.1:{port}';tmp=S/'tmp';tmp.mkdir();env.update(TEMP=str(tmp),TMP=str(tmp),TMPDIR=str(tmp))
p=subprocess.Popen([str(exe)],env=env,stdout=(S/'server.log').open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
try:
 for _ in range(120):
  assert p.poll() is None
  try:
   if urllib.request.urlopen(base+'/health/ready',timeout=2).status==200:break
  except OSError:pass
  time.sleep(.25)
 else:raise RuntimeError('readiness deadline')
 (S/'auth.json').write_text(json.dumps({'admin':'Bearer '+token,'reader':'Bearer '+reader}));(E/'native-absent-final-live.json').write_text(json.dumps({'baseUrl':base,'nativeSha256':a['sha256']})+'\n');print('Owned local-vector Native ready',flush=True)
 deadline=time.monotonic()+3600
 while not (S/'stop').exists() and time.monotonic()<deadline:
  assert p.poll() is None
  if (S/'restart').exists():
   (S/'restart').unlink();p.terminate();p.wait(20)
   p=subprocess.Popen([str(exe)],env=env,stdout=(S/('restart-'+str(time.time_ns())+'.log')).open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
   (S/'restarted.json').write_text(json.dumps({'pid':p.pid,'sameArtifact':a['sha256']})+'\n')
  time.sleep(.25)
finally:
 p.terminate()
 try:p.wait(20)
 except subprocess.TimeoutExpired:p.kill();p.wait()
 (E/('native-absent-final-shutdown.json' if len(sys.argv)>1 else 'native-shutdown.json')).write_text(json.dumps({'ownedNativeExited':p.poll() is not None})+'\n')
