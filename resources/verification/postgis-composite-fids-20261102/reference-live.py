from pathlib import Path
import base64,hashlib,io,json,os,socket,subprocess,sys,tarfile,time,urllib.request,urllib.error,zipfile
ROOT=Path.cwd();R=ROOT/'resources/verification/postgis-composite-fids-20261102';BASE=ROOT/'resources/verification/reference3-runtime-20261030'
SRC=Path('D:/works/projects/GXSOFT/TASTEGEO/sources/v1.0/tastegeo-server/geoserver/geoserver')
COMMIT='43aad8a81dec0d5376ad58f7929b3cac60a7dbbb'
state=R/(sys.argv[1] if len(sys.argv)>1 else 'reference');state.mkdir(exist_ok=False)
data=state/'data';data.mkdir()
archive=subprocess.check_output(['git','-C',str(SRC),'archive',COMMIT+':data/release'])
with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
    for entry in tar.getmembers():
        assert (data/entry.name).resolve().is_relative_to(data.resolve()) and not entry.issym() and not entry.islnk()
    tar.extractall(data,filter='data')
for ws in ['ne','sf','topp','nurc']:
    for file in ['wfs.xml']:
        target=data/'workspaces'/ws/file
        if target.exists():target.unlink()
(data/'security/layers.properties').write_text('*.*.r=*\n*.*.w=ROLE_ADMINISTRATOR\nqa.*.r=ROLE_VIEWER,ROLE_ADMINISTRATOR\nmode=CHALLENGE\n')
import xml.etree.ElementTree as ET,uuid
reader_password=uuid.uuid4().hex
users=data/'security/usergroup/default/users.xml';u=ET.parse(users);ns='http://www.geoserver.org/security/users';ET.register_namespace('',ns)
ET.SubElement(u.getroot().find('{'+ns+'}users'),'{'+ns+'}user',{'enabled':'true','name':'qa_viewer','password':'plain:'+reader_password});u.write(users,encoding='utf-8',xml_declaration=True)
roles=data/'security/role/default/roles.xml';v=ET.parse(roles);ns='http://www.geoserver.org/security/roles';ET.register_namespace('',ns)
ET.SubElement(v.getroot().find('{'+ns+'}roleList'),'{'+ns+'}role',{'id':'ROLE_VIEWER'})
entry=ET.SubElement(v.getroot().find('{'+ns+'}userList'),'{'+ns+'}userRoles',{'username':'qa_viewer'});ET.SubElement(entry,'{'+ns+'}roleRef',{'roleID':'ROLE_VIEWER'});v.write(roles,encoding='utf-8',xml_declaration=True)
(R/'private/reference-auth.json').write_text(json.dumps({'readerUsername':'qa_viewer','readerPassword':reader_password}),encoding='utf-8')

for name in ['tmp','work']:(state/name).mkdir()
m2=Path('C:/Users/whitecalvin/.m2/repository')
jars=list((m2/'org/eclipse/jetty').rglob('12.1.12/*.jar'))
assert any(p.name=='jetty-ee10-webapp-12.1.12.jar' for p in jars)
servlet=m2/'jakarta/servlet/jakarta.servlet-api/6.1.0/jakarta.servlet-api-6.1.0.jar';assert servlet.is_file()
slf4j=m2/'org/slf4j/slf4j-api/2.0.18/slf4j-api-2.0.18.jar';assert slf4j.is_file()
jars += [servlet,slf4j]
java=Path('C:/Users/whitecalvin/.jdks/jdk-21.0.2/bin/java.exe')
cmd=[str(java),'-Xmx1024m','-Djava.awt.headless=true','-Djava.io.tmpdir='+str(state/'tmp'),'-DGEOSERVER_DATA_DIR='+str(data),'-cp',os.pathsep.join(map(str,jars+[BASE/'launcher'])),'ReferenceServer',str(BASE/'runtime'),str(state/'work'),str(state/'port')]
clean={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','POSTGIS','PG'))}
clean.update(TEMP=str(state/'tmp'),TMP=str(state/'tmp'),TMPDIR=str(state/'tmp'))
child=subprocess.Popen(cmd,cwd=state,env=clean,stdin=subprocess.DEVNULL,stdout=(state/'server.log').open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
(R/'reference-process.json').write_text(json.dumps({'pid':child.pid,'command':cmd,'cwd':str(state)})+'\n')
auth='Basic '+base64.b64encode(b'admin:geoserver').decode();base=None
def call(path,method='GET',body=None,authorization=auth):
    h={'content-type':'application/json'}
    if authorization:h['Authorization']=authorization
    req=urllib.request.Request(base+path,data=json.dumps(body).encode() if body is not None else None,headers=h,method=method)
    try:
        with urllib.request.urlopen(req,timeout=45) as v:return v.status,dict(v.headers),v.read()
    except urllib.error.HTTPError as e:return e.code,dict(e.headers),e.read()
try:
    for _ in range(180):
        if child.poll() is not None:raise RuntimeError('Owned reference exited before ready')
        try:
            if (state/'port').exists():
                base='http://127.0.0.1:'+(state/'port').read_text().strip()+'/geoserver'
                status,h,body=call('/rest/about/version.json')
                if status==200:break
        except (OSError,TimeoutError):pass
        time.sleep(1)
    else:raise RuntimeError('Readiness timeout')
    assert '3.1.0-SNAPSHOT' in body.decode()
    (R/'reference-live.json').write_text(json.dumps({'baseUrl':base,'pid':child.pid,'source':'3.1.0-SNAPSHOT/43aad8a','runtimeRevision':'fbf8bbc9','privateFixture':True})+'\n')
    print('owned isolated GeoServer ready',flush=True)
    deadline=time.monotonic()+14400
    while time.monotonic()<deadline and not (state/'stop').exists():
        if child.poll() is not None:raise RuntimeError('Reference unexpectedly exited')
        time.sleep(1)
finally:
    child.terminate()
    try:child.wait(30)
    except subprocess.TimeoutExpired:child.kill();child.wait()
    (R/'reference-live-shutdown.json').write_text(json.dumps({'ownedReferenceExited':child.poll() is not None,'stateRetained':True})+'\n')
