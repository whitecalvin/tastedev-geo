from pathlib import Path
import base64, hashlib, json, sys, urllib.request, urllib.error, xml.etree.ElementTree as ET
R=Path(__file__).resolve().parent
base=sys.argv[1];label=sys.argv[2]
auth=sys.argv[3] if len(sys.argv)>3 else 'Basic '+base64.b64encode(b'admin:geoserver').decode()
out=R/(label+'-bodies');out.mkdir(exist_ok=False)
records=[]
def call(name,path,method='GET',body=None,mime='application/json'):
    payload=json.dumps(body).encode() if isinstance(body,dict) else body
    req=urllib.request.Request(base+path,data=payload,method=method,headers={'Authorization':auth,'Content-Type':mime})
    try:
        with urllib.request.urlopen(req,timeout=40) as v:status,h,b=v.status,dict(v.headers),v.read()
    except urllib.error.HTTPError as e:status,h,b=e.code,dict(e.headers),e.read()
    (out/(name+'.bin')).write_bytes(b)
    normalized={'status':status}
    if method=='GET' and '/rest/' in path and status==200:
        obj=next(iter(json.loads(b).values()));dv=obj.get('disabledVersions',{}).get('org.geotools.util.Version',[])
        if isinstance(dv,dict):dv=[dv]
        normalized.update(enabled=obj.get('enabled'),title=obj.get('title'),disabled=[v['version'] for v in dv])
    elif '/rest/' not in path:
        normalized['contentType']=h.get('Content-Type','').split(';')[0].lower()
        try:
            x=ET.fromstring(b);normalized.update(root=x.tag,version=x.get('version'),errors=[(i.get('exceptionCode',i.get('code')),i.get('locator')) for i in x.iter() if i.tag.split('}')[-1] in ['Exception','ServiceException']])
        except ET.ParseError:pass
    records.append({'case':name,'path':path,'method':method,'body':body.decode() if isinstance(body,bytes) else body,'mime':mime,'sha256':hashlib.sha256(b).hexdigest(),'result':normalized})
    print(name,status,flush=True)
    return status,b

try:
 for svc,hi,lo in [('wms','1.3.0','1.1.1'),('wfs','2.0.0','1.1.0'),('wcs','2.0.1','1.0.0')]:
    g='/rest/services/'+svc+'/settings';w='/rest/services/'+svc+'/workspaces/sf/settings'
    other='/rest/services/'+svc+'/workspaces/topp/settings'
    def put(name,path,disabled,enabled=True):
        d={'name':svc.upper(),'enabled':enabled,'title':name,'disabledVersions':{'org.geotools.util.Version':[{'version':v} for v in disabled]}}
        if svc=='wfs':d.update(serviceLevel='BASIC',maxFeatures=1000000)
        return call(name,path,'PUT',{svc:d})
    def probe(phase):
        for scope in ['', '/sf', '/topp']:
            for v in ['',hi,lo]:
                call(svc+'-'+phase+'-'+(scope[1:] or 'global')+'-'+(v or 'auto'),scope+'/'+svc+'?SERVICE='+svc.upper()+'&REQUEST=GetCapabilities'+('&VERSION='+v if v else ''))
        call(svc+'-'+phase+'-ows','/sf/ows?SERVICE='+svc.upper()+'&REQUEST=GetCapabilities')
    call(svc+'-missing',w+'.json')
    call(svc+'-missing-delete',w,'DELETE')
    put(svc+'-global',g,[hi]);probe('fallback')
    put(svc+'-override',w,[lo]);call(svc+'-read',w+'.json');call(svc+'-other-read',other+'.json');probe('override')
    call(svc+'-partial',w,'PUT',{svc:{'title':svc+'-patched'}});call(svc+'-partial-read',w+'.json')
    put(svc+'-global-off',g,[hi],False);probe('global-off')
    put(svc+'-workspace-off',w,[],False);probe('workspace-off')
    put(svc+'-global-on',g,[],True)
    call(svc+'-delete',w,'DELETE');call(svc+'-deleted-read',w+'.json');probe('deleted')
    # An explicit empty list is an override, not inheritance.
    put(svc+'-global-again',g,[hi]);put(svc+'-empty-override',w,[]);probe('empty')
    call(svc+'-clear',w,'DELETE');put(svc+'-reset',g,[])
    call(svc+'-unknown-get','/rest/services/'+svc+'/workspaces/missing/settings.json')
    call(svc+'-unknown-delete','/rest/services/'+svc+'/workspaces/missing/settings','DELETE')
finally:
 (R/(label+'.json')).write_text(json.dumps({'cases':records,'reference':'3.1.0-SNAPSHOT/43aad8a','scope':'Settings status/selected fields and OWS envelope/version, not full XML or data rendering.'},indent=2)+'\n',encoding='utf-8')
