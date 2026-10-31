from pathlib import Path
import base64,hashlib,io,json,os,socket,subprocess,sys,tarfile,time,urllib.request,urllib.error,zipfile
ROOT=Path.cwd();R=ROOT/'resources/verification/reference3-runtime-20261030'
SRC=Path('D:/works/projects/GXSOFT/TASTEGEO/sources/v1.0/tastegeo-server/geoserver/geoserver')
COMMIT='43aad8a81dec0d5376ad58f7929b3cac60a7dbbb'
state=R/(sys.argv[1] if len(sys.argv)>1 else 'reference');state.mkdir(exist_ok=False)
data=state/'data';data.mkdir()
archive=subprocess.check_output(['git','-C',str(SRC),'archive',COMMIT+':data/release'])
with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
    for entry in tar.getmembers():
        assert (data/entry.name).resolve().is_relative_to(data.resolve()) and not entry.issym() and not entry.islnk()
    tar.extractall(data,filter='data')
(data/'security/layers.properties').write_text('*.*.r=*\n*.*.w=ROLE_ADMINISTRATOR\nne.countries.r=ROLE_LOCKED\nnurc.Img_Sample.r=ROLE_LOCKED\nmode=HIDE\n')
for name in ['tmp','work']:(state/name).mkdir()
m2=Path('C:/Users/whitecalvin/.m2/repository')
jars=list((m2/'org/eclipse/jetty').rglob('12.1.12/*.jar'))
assert any(p.name=='jetty-ee10-webapp-12.1.12.jar' for p in jars)
servlet=m2/'jakarta/servlet/jakarta.servlet-api/6.1.0/jakarta.servlet-api-6.1.0.jar';assert servlet.is_file()
slf4j=m2/'org/slf4j/slf4j-api/2.0.18/slf4j-api-2.0.18.jar';assert slf4j.is_file()
jars += [servlet,slf4j]
java=Path('C:/Users/whitecalvin/.jdks/jdk-21.0.2/bin/java.exe')
cmd=[str(java),'-Xmx1024m','-Djava.awt.headless=true','-Djava.io.tmpdir='+str(state/'tmp'),'-DGEOSERVER_DATA_DIR='+str(data),'-cp',os.pathsep.join(map(str,jars+[R/'launcher'])),'ReferenceServer',str(R/'runtime'),str(state/'work'),str(state/'port')]
clean={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','POSTGIS','PG'))}
clean.update(TEMP=str(state/'tmp'),TMP=str(state/'tmp'),TMPDIR=str(state/'tmp'))
child=subprocess.Popen(cmd,cwd=state,env=clean,stdin=subprocess.DEVNULL,stdout=(state/'server.log').open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
(R/'updates-process.json').write_text(json.dumps({'pid':child.pid,'command':cmd,'cwd':str(state)})+'\n')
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
    import xml.etree.ElementTree as ET
    status,h,body=call('/wcs?SERVICE=WCS&REQUEST=GetCapabilities&VERSION=2.0.1');assert status==200
    current=int(ET.fromstring(body).attrib['updateSequence'])
    probes={}
    for n,version,seq in [('legacy','1.0.0',None),('equal','1.0.0',str(current)),('higher','1.0.0',str(current+1)),('bad','1.0.0','bad'),('lower','1.0.0',str(current-1)),('negative','1.0.0','-1')]:
        probes['WCS-update-'+n]='/wcs?SERVICE=WCS&REQUEST=GetCapabilities&VERSION='+version+('' if seq is None else '&UPDATESEQUENCE='+seq)
    captures=R/'update-responses';captures.mkdir();results=[]
    for name,path in probes.items():
        status,h,body=call(path);(captures/(name+'.bin')).write_bytes(body);node=ET.fromstring(body)
        errors=[(e.attrib.get('exceptionCode',e.attrib.get('code')),e.attrib.get('locator')) for e in node.iter() if e.tag.rsplit('}',1)[-1] in ['Exception','ServiceException']]
        results.append({'case':name,'path':path,'status':status,'contentType':h.get('Content-Type'),'root':node.tag,'version':node.attrib.get('version'),'errors':errors,'children':len(node),'sha256':hashlib.sha256(body).hexdigest()})
    (R/'reference-updates.json').write_text(json.dumps({'currentSequence':current,'cases':results},indent=2)+'\n')
    with zipfile.ZipFile(R/'reference-updates.zip','w',zipfile.ZIP_DEFLATED) as z:
        for p in captures.iterdir():z.write(p,p.name)
    print(json.dumps(results))
finally:
    child.terminate()
    try:child.wait(30)
    except subprocess.TimeoutExpired:child.kill();child.wait()
    (R/'updates-shutdown.json').write_text(json.dumps({'ownedReferenceExited':child.poll() is not None,'stateRetained':True})+'\n')
