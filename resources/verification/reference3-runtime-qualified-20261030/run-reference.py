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
cmd=[str(java),'-Xmx1024m','-Djava.awt.headless=true','-Djava.io.tmpdir='+str(state/'tmp'),'-DGEOSERVER_DATA_DIR='+str(data),'-cp',os.pathsep.join(map(str,jars)),str(R/'ReferenceServer.java'),str(R/'runtime'),str(state/'work'),str(state/'port')]
clean={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','POSTGIS','PG'))}
clean.update(TEMP=str(state/'tmp'),TMP=str(state/'tmp'),TMPDIR=str(state/'tmp'))
child=subprocess.Popen(cmd,cwd=state,env=clean,stdin=subprocess.DEVNULL,stdout=(state/'server.log').open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
(R/'process.json').write_text(json.dumps({'pid':child.pid,'command':cmd,'cwd':str(state)})+'\n')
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
    else:raise RuntimeError('Reference readiness timeout')
    version=json.loads(body);assert '3.1.0-SNAPSHOT' in json.dumps(version)
    (R/'version.json').write_text(json.dumps(version,indent=2)+'\n')
    previous=json.loads((ROOT/'resources/verification/ows-common-20261030/reference-results.json').read_text())
    queries={c['case']:c['path'] for c in previous['cases']}
    for service,path,current,legacy in [('WMS','/wms','1.3.0','1.1.1'),('WFS','/wfs','2.0.0','1.0.0'),('WCS','/wcs','2.0.1','1.0.0'),('WMTS','/gwc/service/wmts','1.0.0','0.9.0')]:
        prefix=f'SERVICE={service}&REQUEST=GetCapabilities'
        variations={'no-version':'','empty-version':'&VERSION=','blank-version':'&VERSION=%20%20','low-version':'&VERSION=0.1.0','middle-version':'&VERSION=1.2.0','malformed-version':'&VERSION=bad','long-component':'&VERSION=100.0.0','version-before-accept':f'&VERSION={legacy}&ACCEPTVERSIONS={current}','version-before-invalid-accept':f'&VERSION={current}&ACCEPTVERSIONS=9.9.9','accept-preference':f'&ACCEPTVERSIONS={legacy},{current}','accept-reversed':f'&ACCEPTVERSIONS={current},{legacy}','empty-accept':'&ACCEPTVERSIONS=','blank-accept':'&ACCEPTVERSIONS=%20%20','invalid-service-high-version':'&VERSION=9.9.9'}
        for name,tail in variations.items():
            q=prefix+tail
            if name=='invalid-service-high-version':q=q.replace('SERVICE='+service,'SERVICE=')
            queries[service+'-'+name]=path+'?'+q
    queries.update({'WMS-wmtver-legacy':'/wms?SERVICE=WMS&REQUEST=GetCapabilities&WMTVER=1.1.1','WMS-version-before-wmtver':'/wms?SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0&WMTVER=1.1.1'})
    responses=R/'responses';responses.mkdir()
    results=[]
    for name,path in queries.items():
        status,h,body=call(path);(responses/(name+'.bin')).write_bytes(body)
        results.append({'case':name,'path':path,'status':status,'contentType':h.get('Content-Type'),'sha256':hashlib.sha256(body).hexdigest()})
    binding={'version':'3.1.0-SNAPSHOT','sourceCommit':COMMIT,'runtimeRevision':json.loads((R/'core-equivalence.json').read_text())['artifactRevision'],'coreEquivalenceSha256':hashlib.sha256((R/'core-equivalence.json').read_bytes()).hexdigest(),'javaSha256':hashlib.sha256(java.read_bytes()).hexdigest(),'containerJars':{str(p):hashlib.sha256(p.read_bytes()).hexdigest() for p in jars},'sampleGitArchiveSha256':hashlib.sha256(archive).hexdigest(),'cases':results}
    (R/'reference-results.json').write_text(json.dumps(binding,indent=2)+'\n')
    with zipfile.ZipFile(R/'reference-responses.zip','w',zipfile.ZIP_DEFLATED) as z:
        for p in responses.iterdir():z.write(p,p.name)
    print(json.dumps({'version':'3.1.0-SNAPSHOT','cases':len(results)}))
finally:
    child.terminate()
    try:child.wait(30)
    except subprocess.TimeoutExpired:child.kill();child.wait()
    (R/'shutdown.json').write_text(json.dumps({'ownedReferenceExited':child.poll() is not None,'stateRetained':True})+'\n')
