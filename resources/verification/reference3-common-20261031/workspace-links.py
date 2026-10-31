from pathlib import Path
import base64,json,sys,urllib.request,urllib.error,urllib.parse,xml.etree.ElementTree as ET
R=Path(__file__).resolve().parent;base=sys.argv[1];label=sys.argv[2]
auth=sys.argv[3] if len(sys.argv)>3 else 'Basic '+base64.b64encode(b'admin:geoserver').decode()
records=[]
def call(path,method='GET',body=None):
 req=urllib.request.Request(path if path.startswith('http') else base+path,method=method,data=json.dumps(body).encode() if body else None,headers={'Authorization':auth,'Content-Type':'application/json'})
 try:
  with urllib.request.urlopen(req,timeout=30) as v:return v.status,v.read()
 except urllib.error.HTTPError as e:return e.code,e.read()
for service,hi,lo,operation in [('wms','1.3.0','1.1.1','GetMap'),('wfs','2.0.0','1.1.0','GetFeature'),('wcs','2.0.1','1.0.0','GetCoverage')]:
 g=f'/rest/services/{service}/settings.json';w=f'/rest/services/{service}/workspaces/sf/settings.json'
 def settings(title,disabled):
  d={'name':service.upper(),'enabled':True,'title':title,'abstrct':'','disabledVersions':{'org.geotools.util.Version':[{'version':v} for v in disabled]}}
  if service=='wfs':d.update(serviceLevel='BASIC',maxFeatures=1000000)
  return {service:d}
 assert call(g,'PUT',settings('GLOBAL LINKS',[hi]))[0]==200
 assert call(w,'PUT',settings('LOCAL LINKS',[lo]))[0]==200
 status,data=call(f'/sf/{service}?SERVICE={service.upper()}&REQUEST=GetCapabilities');root=ET.fromstring(data)
 assert status==200 and root.get('version')==hi,(service,status,data[:200])
 if service=='wms':
  nodes=[e for p in root.iter() if p.tag.split('}')[-1]==operation for e in p.iter() if e.tag.split('}')[-1]=='OnlineResource']
 else:
  nodes=[e for p in root.iter() if p.tag.split('}')[-1]=='Operation' and p.get('name')==operation for e in p.iter() if e.tag.split('}')[-1]=='Get']
 href=next(e.get('{http://www.w3.org/1999/xlink}href') for e in nodes if e.get('{http://www.w3.org/1999/xlink}href'))
 parsed=urllib.parse.urlsplit(href);query=dict(urllib.parse.parse_qsl(parsed.query));query.update(SERVICE=service.upper(),REQUEST='GetCapabilities');query.pop('VERSION',None)
 follow=urllib.parse.urlunsplit((parsed.scheme,parsed.netloc,parsed.path,urllib.parse.urlencode(query),''))
 status,data=call(follow);actual=ET.fromstring(data)
 assert '/sf/' in parsed.path and status==200 and actual.get('version')==hi,(service,parsed.path,status)
 records.append({'service':service,'operation':operation,'pathSuffix':'/sf/'+service,'advertisedPath':parsed.path,'followStatus':status,'followVersion':actual.get('version')})
 assert call(w,'DELETE')[0]==200
 assert call(g,'PUT',settings('RESET',[]))[0]==200
(R/(label+'.json')).write_text(json.dumps({'cases':records,'scope':'Follow advertised operation endpoint with GetCapabilities; local highest enabled while global highest disabled. No map pixels or data-response parity claim.'},indent=2)+'\n')
