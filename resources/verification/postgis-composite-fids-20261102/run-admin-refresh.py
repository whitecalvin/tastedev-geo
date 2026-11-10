"""Run the compiled Admin with only fresh owned credentials and loopback targets."""
from pathlib import Path
import base64, hashlib, json, os, secrets, socket, subprocess, time, urllib.request, uuid
R=Path.cwd();E=Path(__file__).resolve().parent
a=json.loads((E/'admin-refresh-build.json').read_text())
assert all(g['exit']==0 for g in a['gates'])
assert all(hashlib.sha256((R/p).read_bytes()).hexdigest()==h for p,h in a['inputs'].items())
root=R/a['standalone'];assert (root/'server.cjs').is_file()
state=E/'private/admin-refresh';state.mkdir(exist_ok=False)
node=R/'resources/verification/node-security-20261029/node.exe'
assert hashlib.sha256(node.read_bytes()).hexdigest()=='1c331340fa6cac5e4294725959070a143fa0507195a78ad77eed7943f719aac9'
native=json.loads((E/'native-live.json').read_text());auth=json.loads((E/'private/native/auth.json').read_text())
assert native['baseUrl'].startswith('http://127.0.0.1:')
b64=lambda value:base64.urlsafe_b64encode(value).decode().rstrip('=')
def credentials(username,role):
 password=secrets.token_urlsafe(24);salt=secrets.token_bytes(16)
 encoded='$'.join(['pbkdf2-sha256','310000',b64(salt),b64(hashlib.pbkdf2_hmac('sha256',password.encode(),salt,310000))])
 return {'username':username,'role':role,'password':password,'passwordHash':encoded,'id':str(uuid.uuid4())}
accounts=[credentials('composite_admin','admin'),credentials('composite_editor','editor'),credentials('composite_viewer','viewer')]
(state/'auth.json').write_text(json.dumps(accounts),encoding='utf-8')
users=[{k:v for k,v in account.items() if k!='password'}|{'displayName':account['username'],'disabled':False,'createdAt':'2026-11-03T00:00:00Z','updatedAt':'2026-11-03T00:00:00Z'} for account in accounts[1:]]
(state/'users.json').write_text(json.dumps({'version':1,'users':users}),encoding='utf-8')
with socket.socket() as sock:sock.bind(('127.0.0.1',0));port=sock.getsockname()[1]
base=f'http://127.0.0.1:{port}'
env={k:v for k,v in os.environ.items() if not k.startswith(('TASTEGEO','GEOSERVER','POSTGIS','PG','NEXT_'))}
env.update(NODE_ENV='production',HOSTNAME='127.0.0.1',PORT=str(port),NEXT_TELEMETRY_DISABLED='1',__NEXT_PROCESSED_ENV='true',
 TASTEGEO_ADMIN_USERNAME=accounts[0]['username'],TASTEGEO_ADMIN_PASSWORD_HASH=accounts[0]['passwordHash'],
 TASTEGEO_ADMIN_SESSION_SECRET=secrets.token_urlsafe(48),TASTEGEO_ADMIN_DISPLAY_NAME='Composite isolated operator',
 TASTEGEO_ADMIN_CREDENTIALS_FILE=str(state/'credentials.json'),TASTEGEO_ADMIN_USERS_FILE=str(state/'users.json'),
 TASTEGEO_ADMIN_SERVERS_FILE=str(state/'servers.json'),TASTEGEO_ADMIN_AUDIT_FILE=str(state/'audit.jsonl'),
 TASTEGEO_ADMIN_EDIT_OPERATIONS_DIR=str(state/'edit-operations'),TASTEGEO_ADMIN_PUBLICATIONS_DIR=str(state/'publications'),
 TASTEGEO_ADMIN_RESPONSE_SPOOL_DIR=str(state/'response-spool'),TASTEGEO_BASE_URL=native['baseUrl'],
 TASTEGEO_SERVER_NAME='Composite Native isolated',TASTEGEO_AUTH_MODE='bearer',TASTEGEO_BEARER_TOKEN=auth['admin'],
 NEXT_PUBLIC_SITE_URL=base,TEMP=str(E/'private/tmp'),TMP=str(E/'private/tmp'),TMPDIR=str(E/'private/tmp'))
# Persist only freshly generated fixture settings before the process starts.
# This uses our own configuration, never another process's environment.
owned_environment={key:value for key,value in env.items() if key.startswith('TASTEGEO_') or key in {'NODE_ENV','HOSTNAME','PORT','NEXT_PUBLIC_SITE_URL','TEMP','TMP','TMPDIR'}}
(state/'runtime-env.json').write_text(json.dumps(owned_environment),encoding='utf-8')
child=subprocess.Popen([str(node),str(root/'server.cjs')],cwd=root,env=env,stdout=(state/'server.log').open('ab'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
try:
 for _ in range(200):
  assert child.poll() is None,'Owned Admin exited; inspect private log'
  try:
   with urllib.request.urlopen(base+'/login',timeout=2) as response:
    if response.status==200:break
  except OSError:pass
  time.sleep(.2)
 else:raise RuntimeError('Admin readiness deadline')
 (E/'admin-refresh-live.json').write_text(json.dumps({'baseUrl':base,'pid':child.pid,'buildId':a['buildId'],'nativeBaseUrl':native['baseUrl'],'ownedOnly':True},indent=2)+'\n',encoding='utf-8',newline='\n')
 print('Owned isolated Admin ready; fresh credentials remain private.',flush=True)
 deadline=time.monotonic()+14400
 while time.monotonic()<deadline and not (state/'stop').exists():
  assert child.poll() is None,'Owned Admin unexpectedly exited'
  time.sleep(1)
finally:
 child.terminate()
 try:child.wait(30)
 except subprocess.TimeoutExpired:child.kill();child.wait()
 (E/'admin-refresh-shutdown.json').write_text(json.dumps({'ownedAdminExited':child.poll() is not None,'stateRetained':True,'operatingDataTouched':False})+'\n',encoding='utf-8',newline='\n')
