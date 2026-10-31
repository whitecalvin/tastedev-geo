from pathlib import Path
import base64,json,sys,urllib.request,urllib.error,xml.etree.ElementTree as ET
R=Path(__file__).resolve().parent;base=sys.argv[1];label=sys.argv[2]
auth=sys.argv[3] if len(sys.argv)>3 else 'Basic '+base64.b64encode(b'admin:geoserver').decode()
records=[]
for service in ['wms','wfs','wcs']:
    path=f'/rest/services/{service}/workspaces/sf/settings.json'
    for op,method,target,body in [('create','PUT',path,{service:{'name':service.upper(),'title':'DEFAULT2'}}),('read','GET',path,None),('capabilities','GET',f'/sf/{service}?SERVICE={service.upper()}&REQUEST=GetCapabilities',None),('clear','DELETE',path,None)]:
        request=urllib.request.Request(base+target,method=method,data=json.dumps(body).encode() if body else None,headers={'Authorization':auth,'Content-Type':'application/json'})
        try:
            with urllib.request.urlopen(request,timeout=30) as response:status,data=response.status,response.read()
        except urllib.error.HTTPError as e:status,data=e.code,e.read()
        result={'status':status}
        if op=='read' and status==200:
            obj=json.loads(data)[service];result.update(enabled=obj.get('enabled'),title=obj.get('title'))
        elif op=='capabilities':
            x=ET.fromstring(data);result.update(root=x.tag,version=x.get('version'),codes=[i.get('exceptionCode') for i in x.iter() if i.tag.split('}')[-1]=='Exception'])
        records.append({'case':service+'-enabled-global-'+op,'path':target,'method':method,'body':body,'result':result})
(R/(label+'.json')).write_text(json.dumps({'cases':records,'precondition':'Prior default30 reset global enabled=true; no local overrides. Tests new independent disabled state.'},indent=2)+'\n')
