from pathlib import Path
import base64,hashlib,io,json,os,socket,subprocess,sys,tarfile,time,urllib.request,urllib.error,zipfile
ROOT=Path.cwd();R=ROOT/'resources/verification/ows-configured-versions-20261031';BASE=ROOT/'resources/verification/reference3-runtime-20261030'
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
    import xml.etree.ElementTree as ET
    records=[];out=R/'reference-valid-bodies';out.mkdir()
    def capture(name,path,method='GET',payload=None,mime=None):
        headers={'Authorization':auth}
        if mime:headers['Content-Type']=mime
        req=urllib.request.Request(base+path,data=payload,headers=headers,method=method)
        try:
            with urllib.request.urlopen(req,timeout=35) as v:status,h,b=v.status,dict(v.headers),v.read()
        except urllib.error.HTTPError as e:status,h,b=e.code,dict(e.headers),e.read()
        (out/(name+'.bin')).write_bytes(b)
        item={'case':name,'path':path,'method':method,'status':status,'contentType':h.get('Content-Type'),'sha256':hashlib.sha256(b).hexdigest()}
        try:
            x=ET.fromstring(b);item.update(root=x.tag,version=x.get('version'),errors=[(i.get('exceptionCode',i.get('code')),i.get('locator')) for i in x.iter() if i.tag.split('}')[-1] in ['Exception','ServiceException']])
        except ET.ParseError:pass
        records.append(item);return status,b
    queries={
        'wms':['SERVICE=WMS&REQUEST=GetCapabilities','SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0','SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.1.1','SERVICE=WMS&REQUEST=GetCapabilities&ACCEPTVERSIONS=1.3.0','SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0&WMTVER=1.1.1','SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=sf:roads&STYLES=&CRS=EPSG:4326&BBOX=37,-104,38,-103&WIDTH=16&HEIGHT=16&FORMAT=image/png'],
        'wfs':['SERVICE=WFS&REQUEST=GetCapabilities','SERVICE=WFS&REQUEST=GetCapabilities&VERSION=2.0.0','SERVICE=WFS&REQUEST=GetCapabilities&VERSION=1.1.0','SERVICE=WFS&REQUEST=GetCapabilities&ACCEPTVERSIONS=2.0.0','SERVICE=WFS&REQUEST=GetCapabilities&VERSION=2.0.0&ACCEPTVERSIONS=1.1.0','SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=sf:roads&COUNT=1&OUTPUTFORMAT=application/json'],
        'wcs':['SERVICE=WCS&REQUEST=GetCapabilities','SERVICE=WCS&REQUEST=GetCapabilities&VERSION=2.0.1','SERVICE=WCS&REQUEST=GetCapabilities&VERSION=1.0.0','SERVICE=WCS&REQUEST=GetCapabilities&ACCEPTVERSIONS=2.0.1']}
    for svc,profiles in [('wms',[[],['1.3.0'],['1.1.1'],['1.1.1','1.3.0'],[]]),('wfs',[[],['2.0.0'],['1.0.0','1.1.0'],['1.0.0','1.1.0','2.0.0'],[]]),('wcs',[[],['2.0.1'],[]])]:
        capture(svc+'-initial','/rest/services/'+svc+'/settings.json')
        for index,disabled in enumerate(profiles):
            xml=('<'+svc+'><disabledVersions>'+''.join('<org.geotools.util.Version><version>'+v+'</version></org.geotools.util.Version>' for v in disabled)+'</disabledVersions></'+svc+'>').encode()
            status,b=capture(svc+'-set-'+str(index),'/rest/services/'+svc+'/settings','PUT',xml,'application/xml');assert status==200,(svc,status,b[:250])
            capture(svc+'-read-'+str(index),'/rest/services/'+svc+'/settings.json')
            for n,query in enumerate(queries[svc]):
                name=svc+'-'+str(index)+'-'+str(n);capture(name,'/'+svc+'?'+query);records[-1]['disabled']=disabled
    (R/'reference-configured-valid.json').write_text(json.dumps({'cases':records,'source':'3.1.0-SNAPSHOT/43aad8a','runtimeRevision':'fbf8bbc9'},indent=2)+'\n')
    with zipfile.ZipFile(R/'reference-configured-valid.zip','w',zipfile.ZIP_DEFLATED) as z:
        for p in out.iterdir():z.write(p,p.name)
    print('captured='+str(len(records)))
finally:
    child.terminate()
    try:child.wait(30)
    except subprocess.TimeoutExpired:child.kill();child.wait()
    (R/'reference-valid-shutdown.json').write_text(json.dumps({'ownedReferenceExited':child.poll() is not None,'stateRetained':True})+'\n')
