from pathlib import Path
import hashlib, json, os, socket, subprocess, sys, time, urllib.error, urllib.parse, urllib.request, xml.etree.ElementTree as ET

R=Path.cwd();E=Path(__file__).resolve().parent
label=sys.argv[1];exe=Path(sys.argv[2]).resolve();state=E/label;state.mkdir(exist_ok=False)
import shutil,uuid
shutil.copytree(R/'packaging/sample-data',state/'data')
token=uuid.uuid4().hex+uuid.uuid4().hex;reader=uuid.uuid4().hex
with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
env={k:v for k,v in os.environ.items() if not k.startswith(('GEOSERVER','TASTEGEO','POSTGIS','PG'))}
env.update(GEOSERVER_DATA_DIR=str(state/'data'),GEOSERVER_RS_STATE_PATH=str(state/'runtime.json'),GEOSERVER_RS_LISTEN_ADDRESS=f'127.0.0.1:{port}',GEOSERVER_RS_ADMIN_BEARER_TOKEN=token,GEOSERVER_RS_BEARER_TOKEN=reader,GEOSERVER_RS_WATCH_DATA_DIR='false')
p=subprocess.Popen([str(exe)],cwd=R,env=env,stdout=(state/'server.log').open('wb'),stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
native=f'http://127.0.0.1:{port}';reference=json.loads((E/'reference-live.json').read_text())['baseUrl']
import base64
refauth='Basic '+base64.b64encode(b'admin:geoserver').decode()
cases=[]
def add(name,path,query='',body=None):
    cases.append({'case':name,'path':path+('?' + query if query else ''),'method':'POST' if body is not None else 'GET','body':body,'mime':'application/xml' if body is not None else None})
for svc,endpoint,versions in [('WMS','wms',['','1.1.1','1.3.0']),('WFS','wfs',['','1.0.0','1.1.0','2.0.0']),('WCS','wcs',['','1.0.0','1.1.1','2.0.1']),('WMTS','gwc/service/wmts',['','1.0.0'])]:
    for version in versions:
        q='SERVICE='+svc+('&VERSION='+version if version else '')
        for op in ['', '&REQUEST=DefinitelyUnknown', '&REQUEST=GetCapabilities&ACCEPTFORMATS=invalid', '&REQUEST=GetCapabilities&UPDATESEQUENCE=not-a-number']:
            for path in [endpoint,'ows']:
                name=f'{svc}-{version or "default"}-{len(cases)}'
                add(name,'/'+path,q+op)
        for endpoint2 in [endpoint,'ows']:
            add(f'{svc}-{version or "default"}-missing-service-{endpoint2}','/'+endpoint2,('VERSION='+version+'&' if version else '')+'REQUEST=DefinitelyUnknown')
    add(svc+'-invalid-version','/'+endpoint,'SERVICE='+svc+'&VERSION=bad&REQUEST=DefinitelyUnknown')
for svc,ns,versions,op in [('WFS','http://www.opengis.net/wfs',['','1.0.0','1.1.0'],'GetFeature'),('WFS','http://www.opengis.net/wfs/2.0',['','2.0.0'],'GetFeature'),('WCS','http://www.opengis.net/wcs',['','1.0.0'],'DescribeCoverage'),('WCS','http://www.opengis.net/wcs/1.1.1',['','1.1.1'],'DescribeCoverage'),('WCS','http://www.opengis.net/wcs/2.0',['','2.0.1'],'DescribeCoverage'),('WMS','http://www.opengis.net/wms',['','1.1.1','1.3.0'],'GetMap')]:
    for version in versions:
        attrs=' service="'+svc+'"'+(' version="'+version+'"' if version else '')
        for root in ['DefinitelyUnknown',op,'GetCapabilities']:
            for variant in ['normal','missing-service','wrong-service','query-conflict']:
                att=attrs if variant not in ['missing-service','wrong-service'] else attrs.replace(' service="'+svc+'"','' if variant=='missing-service' else ' service="WMS"')
                body='<x:'+root+' xmlns:x="'+ns+'"'+att+'/>'
                add(f'xml-{svc}-{ns.rsplit("/",1)[-1]}-{version or "default"}-{root}-{variant}','/'+svc.lower(), 'SERVICE=WFS&REQUEST=GetFeature&VERSION=1.0.0' if variant=='query-conflict' else '',body)
for endpoint in ['ows','wfs','wms','wcs','ne/ows','missing_workspace/ows']:
    for body in ['<broken','<GetFeature/>','<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"><wfs:Query typeNames="ne:absent"/></wfs:GetFeature>']:
        add('xml-endpoint-'+str(len(cases)),'/'+endpoint,'',body)
for path in ['wfs','ne/wfs','ne/ows','missing_workspace/ows','sf/wfs']:
    for name in ['absent','ne:absent','countries','ne:countries','sf:archsites']:
        add('resource-'+path+'-'+name,'/'+path,'SERVICE=WFS&VERSION=2.0.0&REQUEST=DescribeFeatureType&TYPENAMES='+urllib.parse.quote(name))
for suffix in [
    'REQUEST=DescribeFeatureType&TYPENAMES=alias:countries&NAMESPACES=xmlns(alias,https%3A%2F%2Fwww.naturalearthdata.com)',
    'REQUEST=DescribeFeatureType&TYPENAMES=ne:countries&NAMESPACES=xmlns(ne,urn%3Awrong)',
    'REQUEST=GetFeature&TYPENAMES=(ne:countries)(ne:absent)&OUTPUTFORMAT=application/json&COUNT=1',
    'REQUEST=GetFeature&TYPENAMES=alias:countries&NAMESPACES=xmlns(alias,https%3A%2F%2Fwww.naturalearthdata.com)&OUTPUTFORMAT=application/json&COUNT=1',
]:
    for endpoint in ['/wfs','/ne/ows']:
        add('alias-group-'+str(len(cases)),endpoint,'SERVICE=WFS&VERSION=2.0.0&'+suffix)
for service,version in [('WCS','2.0.1'),('WFS','1.0.0')]:
    for value in ['text/xml','application/xml','foo,application/xml','XML','']:
        add('format-boundary-'+service+'-'+str(len(cases)),'/'+service.lower(),urllib.parse.urlencode({'SERVICE':service,'VERSION':version,'REQUEST':'GetCapabilities','ACCEPTFORMATS':value}))
for service,ns in [('WFS','http://www.opengis.net/wfs'),('WFS','http://www.opengis.net/wfs/2.0'),('WCS','http://www.opengis.net/wcs/2.0')]:
    for op in ['GetCapabilities','GetFeature' if service=='WFS' else 'DescribeCoverage']:
        for version in ['bad','9.9.9','1.0.0']:
            add('xml-version-'+str(len(cases)),'/'+service.lower(),'',f'<x:{op} xmlns:x="{ns}" service="{service}" version="{version}"/>')
for service,ns,version,dataop in [('WFS','http://www.opengis.net/wfs','1.0.0','GetFeature'),('WFS','http://www.opengis.net/wfs','1.1.0','GetFeature'),('WFS','http://www.opengis.net/wfs/2.0','2.0.0','GetFeature'),('WCS','http://www.opengis.net/wcs/2.0','2.0.1','DescribeCoverage'),('WMS','http://www.opengis.net/wms','1.3.0','GetMap')]:
    for op in [dataop,'GetCapabilities']:
        add('xml-malformed-'+str(len(cases)),'/'+service.lower(),'',f'<x:{op} xmlns:x="{ns}" service="{service}" version="{version}"><')
for endpoint in ['/wms','/ne/wms','/ne/ows']:
    for name in ['ne:absent','sf:archsites','sf:absent','ne:countries,sf:archsites']:
        add('virtual-map-'+str(len(cases)),endpoint,urllib.parse.urlencode({'SERVICE':'WMS','VERSION':'1.3.0','REQUEST':'GetMap','LAYERS':name,'STYLES':'','CRS':'EPSG:3857','BBOX':'-20000000,-20000000,20000000,20000000','WIDTH':'32','HEIGHT':'32','FORMAT':'image/png'}))
for endpoint in ['/wcs','/nurc/wcs','/nurc/ows']:
    for name in ['nurc__absent','ne__absent','sf__sfdem','nurc__Img_Sample']:
        add('virtual-coverage-'+str(len(cases)),endpoint,urllib.parse.urlencode({'SERVICE':'WCS','VERSION':'2.0.1','REQUEST':'DescribeCoverage','COVERAGEID':name}))
for operation in ['DescribeCoverage','GetCoverage']:
    for suffix in ['', '&COVERAGEID=nurc__absent']:
        add('default-wcs-data-'+str(len(cases)),'/wcs','SERVICE=WCS&REQUEST='+operation+suffix)
# Same GET decisions must survive form-encoded transport without XML selection.
for c in list(cases):
    if c['body'] is None and '?' in c['path']:
        path,query=c['path'].split('?',1)
        cases.append({**c,'case':'form-'+c['case'],'path':path,'method':'POST','body':query,'mime':'application/x-www-form-urlencoded'})
def call(base,c,auth):
    h={'Authorization':auth}
    if c['mime']:h['Content-Type']=c['mime']
    req=urllib.request.Request(base+c['path'],data=c['body'].encode() if c['body'] is not None else None,headers=h,method=c['method'])
    try:
        with urllib.request.urlopen(req,timeout=30) as v:return v.status,dict(v.headers),v.read()
    except urllib.error.HTTPError as e:return e.code,dict(e.headers),e.read()
def norm(status,h,b):
    d={'status':status,'mime':h.get('Content-Type',h.get('content-type','')).lower().replace(' ', '')}
    try:
        n=ET.fromstring(b);d.update(root=n.tag,version=n.get('version'));errors=[]
        for x in n.iter():
            if x.tag.split('}')[-1] in ['Exception','ServiceException']:errors.append({'code':x.get('exceptionCode',x.get('code')),'locator':x.get('locator')})
        d['errors']=errors
    except ET.ParseError:d['notXml']=True
    return d
for c in json.loads((E/'reference-unused-namespace-probe.json').read_text()):
    add(c['case'],'/wfs',body=c['request'])

try:
    for _ in range(150):
        if p.poll() is not None:raise RuntimeError('Native exited')
        try:
            if urllib.request.urlopen(native+'/health/ready',timeout=1).status==200:break
        except (OSError,TimeoutError):time.sleep(.1)
    else:raise RuntimeError('Native readiness timeout')
    results=[];responses=E/(label+'-bodies');responses.mkdir()
    for i,c in enumerate(cases):
        values={}
        for product,base,auth in [('native',native,'Bearer '+token),('reference',reference,refauth)]:
            status,h,b=call(base,c,auth);(responses/(str(i)+'-'+product+'.bin')).write_bytes(b);values[product]=norm(status,h,b)
        results.append({'case':c['case'],'request':c,'equal':values['native']==values['reference'],**values})
        if i%25==0:(E/(label+'-progress.json')).write_text(json.dumps({'completed':i+1,'total':len(cases)}))
    d={'cases':results,'count':len(results),'equal':sum(x['equal'] for x in results),'different':sum(not x['equal'] for x in results),'nativeSha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'scope':'Selected HTTP/MIME/XML root/version/exception code and locator. Messages, schema and valid operation bodies separately inspected; not full document equivalence.'}
    (E/(label+'-results.json')).write_text(json.dumps(d,indent=2)+'\n')
    safety=[]
    runtime=state/'runtime.json'
    snapshot=lambda:hashlib.sha256(runtime.read_bytes()).hexdigest() if runtime.exists() else None
    before=snapshot()
    xmls=[('GetFeature','<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"/>'),('Transaction','<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" service="WFS" version="2.0.0"><wfs:Delete typeName="ne:countries"><fes:Filter><fes:ResourceId rid="countries.-1"/></fes:Filter></wfs:Delete></wfs:Transaction>')]
    for operation,body in xmls:
        for who,auth,expected in [('anonymous','Bearer invalid-fixture',401),('reader','Bearer '+reader,403 if operation=='Transaction' else None)]:
            c={'path':'/wfs?SERVICE=WMS&REQUEST=GetCapabilities','method':'POST','body':body,'mime':'application/xml'}
            status,h,b=call(native,c,auth)
            (E/(label+'-safety-progress.json')).write_text(json.dumps({'case':operation+'-'+who,'status':status,'expected':expected})+'\n')
            assert status==expected if expected is not None else status>=400
            safety.append({'case':operation+'-'+who,'status':status,'pass':True})
    read_xml='<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:ne="https://www.naturalearthdata.com" service="WFS" version="2.0.0" count="1" outputFormat="application/json"><wfs:Query typeNames="ne:countries"/></wfs:GetFeature>'
    c={'path':'/wfs?SERVICE=WFS&REQUEST=Transaction&VERSION=2.0.0','method':'POST','body':read_xml,'mime':'application/xml'}
    status,h,b=call(native,c,'Bearer '+reader);assert status==200
    assert json.loads(b)['type']=='FeatureCollection'
    safety.append({'case':'XML-read-does-not-execute-query-transaction','status':status,'pass':True})
    c['body']='<wfs:Unknown xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"/>'
    status,h,b=call(native,c,'Bearer '+reader);assert status==403
    safety.append({'case':'unsupported-XML-cannot-fall-through-to-query-write','status':status,'pass':True})
    hidden=[]
    for name in ['sf:archsites','sf:not_present']:
        c={'path':'/ne/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=DescribeFeatureType&TYPENAMES='+name,'method':'GET','body':None,'mime':None}
        status,h,b=call(native,c,'Bearer '+token);assert status==400;hidden.append(b)
    assert hidden[0]==hidden[1]
    safety.append({'case':'virtual-schema-known-and-unknown-foreign-names-indistinguishable','pass':True})
    hidden=[]
    for name in ['sf:archsites','sf:not_present']:
        c={'path':'/ne/wfs','method':'POST','body':'<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:sf="http://www.openplans.org/spearfish" xmlns:fes="http://www.opengis.net/fes/2.0" service="WFS" version="2.0.0"><wfs:Delete typeName="'+name+'"><fes:Filter><fes:ResourceId rid="archsites.-1"/></fes:Filter></wfs:Delete></wfs:Transaction>','mime':'application/xml'}
        status,h,b=call(native,c,'Bearer '+reader);assert status==400;hidden.append(b)
    assert hidden[0]==hidden[1]
    safety.append({'case':'virtual-write-known-and-unknown-foreign-names-indistinguishable','pass':True})
    assert snapshot()==before
    safety.append({'case':'denied-and-invalid-XML-preserves-runtime','pass':True})
    d['safety']=safety
    (E/(label+'-results.json')).write_text(json.dumps(d,indent=2)+'\n');print(json.dumps({k:v for k,v in d.items() if k not in ['cases']}))
finally:
    p.terminate();p.wait(20);(E/(label+'-shutdown.json')).write_text(json.dumps({'ownedNativeExited':True,'dataRetained':True})+'\n')
