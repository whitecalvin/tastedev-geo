from pathlib import Path
import base64,hashlib,io,json,os,socket,subprocess,sys,tarfile,time,urllib.request,urllib.error,zipfile
ROOT=Path.cwd();R=ROOT/'resources/verification/ows-exceptions-20261030';BASE=ROOT/'resources/verification/reference3-runtime-20261030'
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
    baseline=json.loads((ROOT/'resources/verification/reference3-runtime-qualified-20261030/final-r2-results.json').read_text())
    queries=[(c['case'],c['path']) for c in baseline['cases'] if not c['equal']]
    queries += [('duplicate-'+key,'/wfs?SERVICE=WFS&REQUEST=GetCapabilities&VERSION=2.0.0&'+key+'='+value) for key,value in [('REQUEST','GetFeature'),('VERSION','1.0.0'),('WMTVER','1.1.1&WMTVER=1.3.0'),('ACCEPTVERSIONS','1.0.0&ACCEPTVERSIONS=2.0.0'),('UPDATESEQUENCE','1&UPDATESEQUENCE=2')]]
    results=[];out=R/'reference-extra-bodies';out.mkdir()
    for label,path in queries:
        for method in ['GET','POST']:
            endpoint,_,query=path.partition('?')
            h={'Authorization':auth};payload=None;target=path
            if method=='POST':h['Content-Type']='application/x-www-form-urlencoded';payload=query.encode();target=endpoint
            req=urllib.request.Request(base+target,data=payload,headers=h,method=method)
            try:
                with urllib.request.urlopen(req,timeout=30) as v:status,headers,body=v.status,dict(v.headers),v.read()
            except urllib.error.HTTPError as e:status,headers,body=e.code,dict(e.headers),e.read()
            case=label+'-'+method;(out/(case+'.bin')).write_bytes(body)
            results.append({'case':case,'path':path,'method':method,'status':status,'contentType':headers.get('Content-Type'),'sha256':hashlib.sha256(body).hexdigest()})
    (R/'reference-extra.json').write_text(json.dumps({'cases':results,'activeReference':'3.1.0-SNAPSHOT/43aad8a','runtimeRevision':'fbf8bbc9','inputEquivalenceProof':'../reference3-runtime-qualified-20261030/core-equivalence.json'},indent=2)+'\n')
    with zipfile.ZipFile(R/'reference-extra.zip','w',zipfile.ZIP_DEFLATED) as z:
        for p in out.iterdir():z.write(p,p.name)
    print('fresh reference GET/form cases='+str(len(results)))
finally:
    child.terminate()
    try:child.wait(30)
    except subprocess.TimeoutExpired:child.kill();child.wait()
    (R/'reference-shutdown.json').write_text(json.dumps({'ownedReferenceExited':child.poll() is not None,'stateRetained':True})+'\n')
