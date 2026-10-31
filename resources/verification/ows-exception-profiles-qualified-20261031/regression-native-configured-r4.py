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
def disabled_list(body,svc):
    v=json.loads(body)[svc].get('disabledVersions',{}).get('org.geotools.util.Version',[])
    if isinstance(v,dict):v=[v]
    return [item['version'] for item in v]
def normalized(status,h,data):
    result=decision(status,h,data)
    if 'errors' in result:result['errors']=[e for e in result['errors'] if e[0]]
    if result.get('nonXml'):
        result['contentType']=h.get('Content-Type',h.get('content-type','')).split(';')[0].lower()
        if data.startswith(b'\x89PNG'):result['kind']='PNG'
        else:
            try:result['kind']=json.loads(data).get('type','json')
            except (ValueError,AttributeError):result['kind']='other'
    return result
try:
    for _ in range(200):
        if child.poll() is not None:raise RuntimeError('Owned native exited')
        try:
            if call('/health/ready')[0]==200:break
        except (OSError,TimeoutError):pass
        time.sleep(.1)
    else:raise RuntimeError('Native readiness deadline')
    results=[];out=state/'responses';out.mkdir()
    ref=json.loads((r/'reused-reference-configured-valid.json').read_text())
    with zipfile.ZipFile(r/'reused-reference-configured-valid.zip') as z:
        for c in ref['cases']:
            svc=c['case'].split('-')[0];method=c['method'];path=c['path']
            if method=='PUT':
                index=c['case'].rsplit('-',1)[1];items=disabled_list(z.read(svc+'-read-'+index+'.bin'),svc)
                body=('<'+svc+'><disabledVersions>'+''.join('<org.geotools.util.Version><version>'+v+'</version></org.geotools.util.Version>' for v in items)+'</disabledVersions></'+svc+'>').encode()
                status,h,data=call(path,method='PUT',body=body,ctype='application/xml');expected={'status':c['status']};actual={'status':status}
            elif 'disabled' not in c:
                status,h,data=call(path);expected={'status':c['status'],'disabledVersions':disabled_list(z.read(c['case']+'.bin'),svc)};actual={'status':status,'disabledVersions':disabled_list(data,svc)}
            else:
                status,h,data=call(path);expected=normalized(c['status'],{'Content-Type':c['contentType'] or ''},z.read(c['case']+'.bin'));actual=normalized(status,h,data)
            (out/(c['case']+'.bin')).write_bytes(data);results.append({'case':c['case'],'reference':expected,'native':actual,'equal':expected==actual,'sha256':hashlib.sha256(data).hexdigest()})
    last={}
    for c in json.loads((r/'reused-reference-xml.json').read_text())['cases']:
        svc=c['service']
        if last.get(svc)!=c['disabled']:
            payload=json.dumps({svc:{'disabledVersions':{'org.geotools.util.Version':[{'version':v} for v in c['disabled']]}}}).encode()
            assert call('/rest/services/'+svc+'/settings.json',method='PUT',body=payload,ctype='application/json')[0]==200
            last[svc]=c['disabled']
        status,h,data=call('/'+svc,method='POST',body=c['request'].encode(),ctype='application/xml');(out/('xml-'+c['case']+'.bin')).write_bytes(data)
        expected={k:c[k] for k in ['status','root','version']};expected['contentType']=c['contentType'].lower().replace(' ','');expected['errors']=[tuple(e) for e in c['errors']]
        actual=normalized(status,h,data);results.append({'case':'xml-'+c['case'],'reference':expected,'native':actual,'equal':expected==actual})
    extras=[]
    def put(svc,value,auth=True):return call('/rest/services/'+svc+'/settings.json',auth=auth,method='PUT',body=json.dumps({svc:value}).encode(),ctype='application/json')
    for svc in ['wms','wfs','wcs']:assert put(svc,{'disabledVersions':{'org.geotools.util.Version':[]}})[0]==200
    assert put('wms',{'disabledVersions':{'org.geotools.util.Version':{'version':'1.3.0'}}})[0]==200
    assert call('/wms?SERVICE=WMS&REQUEST=GetCapabilities')[0]==200
    assert normalized(*call('/wms?SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0'))['errors']==[('ServiceUnavailable',None)]
    assert call('/wms?SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0',auth=False)[0]==401;extras.append('authentication-before-disabled-version')
    before=(state/'runtime.json').read_bytes()
    assert put('wms',{'disabledVersions':{'org.geotools.util.Version':[]}},auth=reader)[0]==403
    assert (state/'runtime.json').read_bytes()==before;extras.append('reader-config-write-denied-no-state-change')
    for bad in [{'unknown':['1.3.0']},{'org.geotools.util.Version':'1.3.0'},{'org.geotools.util.Version':[{'version':'1.3.0'}]*17}]:
        assert put('wms',{'disabledVersions':bad})[0]==400
        assert (state/'runtime.json').read_bytes()==before
    extras.append('invalid-settings-three-cases-preserve-runtime')
    assert put('wms',{'title':'Isolated title preserves version policy'})[0]==200
    assert disabled_list(call('/rest/services/wms/settings.json')[2],'wms')==['1.3.0'];extras.append('partial-update-preserves-disabled-versions')
    child.terminate();child.wait(15)
    child=subprocess.Popen([str(exe)],cwd=root,env=env,stdin=subprocess.DEVNULL,stdout=(state/'restart.log').open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
    for _ in range(200):
        try:
            if call('/health/ready')[0]==200:break
        except (OSError,TimeoutError):pass
        time.sleep(.1)
    else:raise RuntimeError('Restart readiness deadline')
    assert disabled_list(call('/rest/services/wms/settings.json')[2],'wms')==['1.3.0'];assert normalized(*call('/wms?SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0'))['errors']==[('ServiceUnavailable',None)];extras.append('restart-retains-disabled-policy')
    assert put('wms',{'disabledVersions':{'org.geotools.util.Version':[]}})[0]==200
    assert not normalized(*call('/wms?SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0'))['errors'];extras.append('explicit-empty-list-reenables-version')
    record={'exeSha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'cases':results,'equal':sum(c['equal'] for c in results),'different':sum(not c['equal'] for c in results),'extra':extras,'scope':'72 KVP +16 XML OWS decisions;29 REST settings status/disabled list readback. Empty mutation bodies do not compare Content-Type; whole settings payloads are not equal claims.'}
    (r/'native-configured-root-results.json').write_text(json.dumps(record,indent=2)+'\n');print(json.dumps({'equal':record['equal'],'different':record['different'],'differences':[c for c in results if not c['equal']],'extra':extras}))
finally:
    child.terminate()
    try:child.wait(10)
    except subprocess.TimeoutExpired:child.kill();child.wait()
    (r/'native-configured-r4-shutdown.json').write_text(json.dumps({'ownedNativeExited':child.poll() is not None,'stateRetained':True})+'\n')
