from pathlib import Path
import base64,json,sys,urllib.request,urllib.error,xml.etree.ElementTree as ET
R=Path(__file__).resolve().parent;base=sys.argv[1];label=sys.argv[2]
auth=sys.argv[3] if len(sys.argv)>3 else 'Basic '+base64.b64encode(b'admin:geoserver').decode()
records=[]
def call(case,path,method='GET',body=None):
    req=urllib.request.Request(base+path,method=method,data=json.dumps(body).encode() if body else None,headers={'Authorization':auth,'Content-Type':'application/json'})
    try:
        with urllib.request.urlopen(req,timeout=30) as v:status,b=v.status,v.read()
    except urllib.error.HTTPError as e:status,b=e.code,e.read()
    result={'status':status}
    if method=='GET' and status==200:
        if path.startswith('/rest/'):
            obj=next(iter(json.loads(b).values()));d=obj.get('disabledVersions',{}).get('org.geotools.util.Version',[])
            if isinstance(d,dict):d=[d]
            result.update(enabled=obj.get('enabled'),title=obj.get('title'),abstract=obj.get('abstract',obj.get('abstrct')) or '',disabled=[v['version'] for v in d])
            if '/services/wfs/' in path:result.update(level=obj.get('serviceLevel'),maxFeatures=obj.get('maxFeatures'))
        else:
            x=ET.fromstring(b);result.update(root=x.tag,version=x.get('version'))
    records.append({'case':case,'path':path,'method':method,'body':json.loads(json.dumps(body)),'result':result})
try:
 for service,version in [('wms','1.3.0'),('wfs','2.0.0'),('wcs','2.0.1')]:
    g=f'/rest/services/{service}/settings.json';w=f'/rest/services/{service}/workspaces/sf/settings.json'
    global_settings={'name':service.upper(),'enabled':False,'title':'GLOBAL','abstrct':'GLOBAL','disabledVersions':{'org.geotools.util.Version':[{'version':version}]}}
    if service=='wfs':global_settings.update(serviceLevel='BASIC',maxFeatures=5)
    call(service+'-global',g,'PUT',{service:global_settings})
    call(service+'-delete',w,'DELETE')
    call(service+'-create-defaults',w,'PUT',{service:{'name':service.upper(),'title':'LOCAL'}})
    call(service+'-read-defaults',w)
    call(service+'-read-global',g)
    call(service+'-local-capabilities',f'/sf/{service}?SERVICE={service.upper()}&REQUEST=GetCapabilities')
    call(service+'-partial',w,'PUT',{service:{'title':'PATCHED'}})
    call(service+'-read-patched',w)
    call(service+'-clear',w,'DELETE')
    global_settings.update(enabled=True,title='RESET',abstrct='',disabledVersions={'org.geotools.util.Version':[]})
    if service=='wfs':global_settings.update(maxFeatures=1000000)
    call(service+'-reset',g,'PUT',{service:global_settings})
finally:
 (R/(label+'.json')).write_text(json.dumps({'cases':records,'reference':'3.1.0-SNAPSHOT/43aad8a','scope':'Independent default enabled,disabled list,abstract,WFS COMPLETE/int32max; name/title supplied for portable creation.'},indent=2)+'\n')
