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
try:
    for _ in range(200):
        if child.poll() is not None:raise RuntimeError('Owned native exited')
        try:
            if call('/health/ready')[0]==200:break
        except (OSError,TimeoutError):pass
        time.sleep(.1)
    else:raise RuntimeError('Native readiness deadline')
    ref=json.loads((r/'reused-reference-results.json').read_text())
    results=[];out=state/'responses';out.mkdir()
    with zipfile.ZipFile(r/'reused-reference-responses.zip') as z:
        for c in ref['cases']:
            status,h,data=call(c['path']);(out/(c['case']+'.bin')).write_bytes(data)
            expected=decision(c['status'],{'Content-Type':c['contentType'] or ''},z.read(c['case']+'.bin'))
            actual=decision(status,h,data)
            results.append({'case':c['case'],'path':c['path'],'reference':expected,'native':actual,'equal':expected==actual,'nativeSha256':hashlib.sha256(data).hexdigest()})
    # Additional newly measured reader-stage and sequence contracts.
    probe=json.loads((r/'reused-reference-probes.json').read_text())
    with zipfile.ZipFile(r/'reused-reference-probes.zip') as z:
        for c in probe['cases']:
            status,h,data=call(c['path']);(out/(c['case']+'.bin')).write_bytes(data)
            expected=decision(c['status'],{'Content-Type':c['contentType'] or ''},z.read(c['case']+'.bin'))
            actual=decision(status,h,data)
            results.append({'case':c['case'],'path':c['path'],'reference':expected,'native':actual,'equal':expected==actual,'nativeSha256':hashlib.sha256(data).hexdigest()})
    status,h,data=call('/wcs?SERVICE=WCS&REQUEST=GetCapabilities&VERSION=1.0.0')
    current=int(ET.fromstring(data).attrib['updateSequence'])
    updates=json.loads((r/'reused-reference-updates.json').read_text())
    for c,value in zip(updates['cases'],[None,current,current+1,'bad',current-1,-1]):
        path='/wcs?SERVICE=WCS&REQUEST=GetCapabilities&VERSION=1.0.0'+('' if value is None else '&UPDATESEQUENCE='+str(value))
        status,h,data=call(path);(out/(c['case']+'.bin')).write_bytes(data)
        expected={k:c[k] for k in ['status','root','version','errors']};expected['contentType']=c['contentType'].lower().replace(' ','');expected['errors']=[tuple(e) for e in expected['errors']]
        actual=decision(status,h,data)
        equal=expected==actual and ((len(ET.fromstring(data))==0)==(c['children']==0))
        results.append({'case':c['case'],'path':path,'reference':expected,'native':actual,'equal':equal,'nativeSha256':hashlib.sha256(data).hexdigest(),'sequenceComparedRelativeToEachCatalog':True})
    additional=json.loads((r/'reused-reference-extra.json').read_text())
    with zipfile.ZipFile(r/'reused-reference-extra.zip') as z:
        for c in additional['cases']:
            endpoint,_,query=c['path'].partition('?')
            args={'method':'POST','body':query.encode(),'ctype':'application/x-www-form-urlencoded'} if c['method']=='POST' else {}
            path=endpoint if c['method']=='POST' else c['path']
            status,h,data=call(path,**args);(out/(c['case']+'.bin')).write_bytes(data)
            expected=decision(c['status'],{'Content-Type':c['contentType'] or ''},z.read(c['case']+'.bin'))
            actual=decision(status,h,data)
            results.append({'case':c['case'],'path':c['path'],'method':c['method'],'reference':expected,'native':actual,'equal':expected==actual,'nativeSha256':hashlib.sha256(data).hexdigest()})
    extra=[]
    (r/(phase+'-capture-checkpoint.json')).write_text(json.dumps({'exeSha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'cases':results},indent=2)+'\n')
    if phase!='before':
        def check(name,path,expected,**kwargs):
            status,_,_=call(path,**kwargs);assert status==expected,(name,status,expected);extra.append({'case':name,'status':status})
        check('anonymous-padded-service-still401','/wfs?SERVICE=%20WFS%20&REQUEST=%20GetCapabilities%20&VERSION=2.0.0',401,auth=False)
        check('anonymous-unknown-WFS-still401','/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=MissingOperation',401,auth=False)
        check('anonymous-unknown-WCS-still401','/wcs?SERVICE=WCS&VERSION=2.0.1&REQUEST=MissingOperation',401,auth=False)
        check('reader-padded-capabilities200','/wfs?SERVICE=%20WFS%20&REQUEST=%20GetCapabilities%20&VERSION=2.0.0',200,auth=reader)
        before=(state/'runtime.json').read_bytes() if (state/'runtime.json').exists() else None
        # A KVP Transaction without an XML transaction fails parsing before the
        # policy gate. Use a syntactically valid write with no resource preparse.
        check('reader-normalized-write-denied403','/wfs?SERVICE=%20WFS%20&REQUEST=%20DropStoredQuery%20&VERSION=2.0.0&STOREDQUERY_ID=isolated-absent',403,auth=reader)
        after=(state/'runtime.json').read_bytes() if (state/'runtime.json').exists() else None
        assert before==after;extra.append({'case':'denied-normalized-write-preserves-state','unchanged':True})
        check('form-post-normalizes-common-fields','/wfs',200,method='POST',body=b'SERVICE=%20WFS%20&REQUEST=%20GetCapabilities%20&VERSION=%202.0.0%20',ctype='application/x-www-form-urlencoded')
        check('reader-feature-access-preserved','/wfs?SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=ne:countries&COUNT=1&OUTPUTFORMAT=application/json',200,auth=reader)
        check('wcs-invalid-service-still-authenticates-first','/wcs?SERVICE=wcs&REQUEST=GetCapabilities&VERSION=2.0.1',401,auth=False)
    record={'phase':phase,'exeSha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'cases':results,'extra':extra,'equal':sum(c['equal'] for c in results),'different':sum(not c['equal'] for c in results)}
    (r/(phase+'-results.json')).write_text(json.dumps(record,indent=2)+'\n')
    print(json.dumps({'phase':phase,'equal':record['equal'],'different':record['different'],'differences':[(c['case'],c['reference'],c['native']) for c in results if not c['equal']]}))
finally:
    child.terminate()
    try:child.wait(10)
    except subprocess.TimeoutExpired:child.kill();child.wait()
    (r/(phase+'-shutdown.json')).write_text(json.dumps({'ownedNativeExited':child.poll() is not None,'stateRetained':True})+'\n')
