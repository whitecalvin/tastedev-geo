from pathlib import Path
import hashlib,json,os,shutil,socket,subprocess,sys,time,urllib.request,urllib.error,uuid,zipfile,xml.etree.ElementTree as ET
r=Path(__file__).resolve().parent;root=r.parents[2]
phase=sys.argv[1];exe=Path(sys.argv[2]).resolve();state=r/phase
state.mkdir(exist_ok=False)
shutil.copytree(root/'packaging/sample-data',state/'data')
with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
env={k:v for k,v in os.environ.items() if not k.startswith(('TASTEGEO','GEOSERVER','POSTGIS','PG'))}
token=str(uuid.uuid4())+str(uuid.uuid4());reader=str(uuid.uuid4())
env.update(GEOSERVER_DATA_DIR=str(state/'data'),GEOSERVER_RS_STATE_PATH=str(state/'runtime.json'),GEOSERVER_RS_LISTEN_ADDRESS=f'127.0.0.1:{port}',GEOSERVER_RS_ADMIN_BEARER_TOKEN=token,GEOSERVER_RS_BEARER_TOKEN=reader,GEOSERVER_RS_WATCH_DATA_DIR='false')
(state/'data/wms.xml').write_text('<wms><title>Isolated imported policy</title><enabled>true</enabled><watermark><enabled>false</enabled></watermark><disabledVersions><org.geotools.util.Version><version>1.3.0</version></org.geotools.util.Version></disabledVersions></wms>')
child=subprocess.Popen([str(exe)],cwd=root,env=env,stdin=subprocess.DEVNULL,stdout=(state/'native.log').open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
base=f'http://127.0.0.1:{port}'
def call(path,auth=True,method='GET',body=None,ctype=None):
    h={'Authorization':'Bearer '+(auth if isinstance(auth,str) else token)} if auth else {}
    if ctype:h['Content-Type']=ctype
    req=urllib.request.Request(base+path,data=body,method=method,headers=h)
    try:
        with urllib.request.urlopen(req,timeout=30) as v:return v.status,dict(v.headers),v.read()
    except urllib.error.HTTPError as e:return e.code,dict(e.headers),e.read()
def decision(status,headers,data):
    try:
        node=ET.fromstring(data)
        errors=[(n.attrib.get('exceptionCode',n.attrib.get('code')),n.attrib.get('locator')) for n in node.iter() if n.tag.rsplit('}',1)[-1] in ['Exception','ServiceException']]
        return {'status':status,'contentType':headers.get('Content-Type',headers.get('content-type','')).lower().replace(' ',''),'root':node.tag,'version':node.attrib.get('version'),'errors':errors}
    except ET.ParseError:return {'status':status,'nonXml':True}
checks=[]
def ready():
    for _ in range(150):
        if child.poll() is not None:return False
        try:
            if call('/health/ready')[0]==200:return True
        except (OSError,TimeoutError):pass
        time.sleep(.1)
    return False
def restart(label,xml):
    global child
    child.terminate();child.wait(15)
    (state/'data/wms.xml').write_text(xml);env['GEOSERVER_RS_STATE_PATH']=str(state/(label+'.json'))
    child=subprocess.Popen([str(exe)],cwd=root,env=env,stdin=subprocess.DEVNULL,stdout=(state/(label+'.log')).open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
try:
    assert ready()
    settings=json.loads(call('/rest/services/wms/settings.json')[2])['wms'];assert settings['enabled'] is True
    assert settings['disabledVersions']['org.geotools.util.Version']['version']=='1.3.0'
    x=ET.fromstring(call('/wms?SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0')[2]);assert x.tag.endswith('ExceptionReport');checks.append('global-import-disabled-policy-enforced')
    x=ET.fromstring(call('/wms?SERVICE=WMS&REQUEST=GetCapabilities')[2]);assert x.get('version')=='1.1.1';checks.append('nested-watermark-enabled-is-not-service-enabled')
    restart('source-off','<wms><enabled>false</enabled></wms>');assert ready()
    settings=json.loads(call('/rest/services/wms/settings.json')[2])['wms'];assert settings['enabled'] is False;checks.append('missing-title-does-not-drop-disabled-service')
    x=ET.fromstring(call('/wms?SERVICE=WMS&REQUEST=GetCapabilities')[2]);assert x.tag.endswith('ExceptionReport') or x.tag.endswith('ServiceExceptionReport');checks.append('source-disabled-service-cannot-return-capabilities')
    restart('source-invalid','<wms><title>Malformed version object</title><disabledVersions><org.geotools.util.Version>1.3.0</org.geotools.util.Version></disabledVersions></wms>')
    assert not ready();checks.append('malformed-import-fails-closed')
    (r/'native-import-results.json').write_text(json.dumps({'pass':True,'checks':checks,'nativeSha256':hashlib.sha256(exe.read_bytes()).hexdigest()},indent=2)+'\n');print(json.dumps(checks))
finally:
    child.terminate()
    try:child.wait(10)
    except subprocess.TimeoutExpired:child.kill();child.wait()
    (r/'native-import-shutdown.json').write_text(json.dumps({'ownedNativeExited':child.poll() is not None,'stateRetained':True})+'\n')
