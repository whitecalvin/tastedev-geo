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
(R/'modes-process.json').write_text(json.dumps({'pid':child.pid,'command':cmd,'cwd':str(state)})+'\n')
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
    probes={}
    for version,wmtver in [('1.1.1','1.3.0'),('1.3.0','9.9.9'),('9.9.9','1.1.1'),('bad','1.1.1'),('1.3.0','bad')]:
        probes['WMS-alias-'+version+'-'+wmtver]='/wms?SERVICE=WMS&REQUEST=GetCapabilities&VERSION='+version+'&WMTVER='+wmtver
    for version,accepted in [('2.0.0','1.1.0'),('1.1.0','2.0.0'),('2.0.0','bad'),('1.1.0','bad'),('1.1.0','0.1.0'),('1.1.0',''),('2.0.0','1.1.0,2.0.0')]:
        probes['WFS-stage-'+version+'-'+accepted]='/wfs?SERVICE=WFS&REQUEST=GetCapabilities&VERSION='+version+'&ACCEPTVERSIONS='+accepted
    extras=[];probe_dir=R/'probe-responses';probe_dir.mkdir()
    for name,path in probes.items():
        status,h,body=call(path);(probe_dir/(name+'.bin')).write_bytes(body)
        extras.append({'case':name,'path':path,'status':status,'contentType':h.get('Content-Type'),'sha256':hashlib.sha256(body).hexdigest()})
    (R/'reference-probes.json').write_text(json.dumps({'cases':extras},indent=2)+'\n')
    with zipfile.ZipFile(R/'reference-probes.zip','w',zipfile.ZIP_DEFLATED) as z:
        for p in probe_dir.iterdir():z.write(p,p.name)
    reader_name='reference3_reader';password='isolated-reference3-reader'
    status,_,_=call('/rest/security/usergroup/users','POST',{'user':{'userName':reader_name,'password':password,'enabled':True}});assert status==201,status
    reader='Basic '+base64.b64encode((reader_name+':'+password).encode()).decode()
    reference=json.loads((ROOT/'resources/verification/ows-common-20261030/reference-normalized.json').read_text());queries=reference['queries'];results=[];captures=R/'mode-responses';captures.mkdir()
    for mode in ['HIDE','CHALLENGE','MIXED']:
        status,_,_=call('/rest/security/acl/catalog.json','PUT',{'mode':mode});assert status==200,(mode,status)
        for actor,authorization in [('anonymous',None),('reader',reader),('admin',auth)]:
            for name,path in queries.items():
                status,h,body=call(path,authorization=authorization);text=body.decode(errors='replace');out=captures/mode/actor;out.mkdir(parents=True,exist_ok=True);(out/(name+'.bin')).write_bytes(body)
                import re
                results.append({'mode':mode,'actor':actor,'case':name,'status':status,'challenge':h.get('WWW-Authenticate',h.get('Www-Authenticate')),'privateListed':('nurc__Img_Sample' in text if name=='wcsCapabilities' else 'ne:countries' in text),'exceptionCodes':re.findall(r'<(?:\w+:)?(?:ServiceException|Exception)\b[^>]*\b(?:exceptionCode|code)="([^"]+)"',text),'sha256':hashlib.sha256(body).hexdigest()})
    (R/'reference-modes.json').write_text(json.dumps({'version':'3.1.0-SNAPSHOT','queries':queries,'cases':results,'requestCorpusOnlyReused':True},indent=2)+'\n')
    with zipfile.ZipFile(R/'reference-modes.zip','w',zipfile.ZIP_DEFLATED) as z:
        for p in captures.rglob('*.bin'):z.write(p,p.relative_to(captures).as_posix())
    print(json.dumps({'modes':len(results),'probes':len(extras),'version':'3.1.0-SNAPSHOT'}))
finally:
    child.terminate()
    try:child.wait(30)
    except subprocess.TimeoutExpired:child.kill();child.wait()
    (R/'modes-shutdown.json').write_text(json.dumps({'ownedReferenceExited':child.poll() is not None,'stateRetained':True})+'\n')
