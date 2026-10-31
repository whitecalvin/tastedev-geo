from pathlib import Path
import json,urllib.request,urllib.error,base64,xml.etree.ElementTree as ET,subprocess
E=Path(__file__).resolve().parent;R=Path.cwd();auth=json.loads((E/'native-final/auth.json').read_text());cases=[];bodies=E/'gml-broker-bodies';bodies.mkdir(exist_ok=False)
def call(base,path,body=None,token=None,extra=None):
 h={'Content-Type':'application/xml'}
 if token:h['Authorization']=token
 h.update(extra or {});req=urllib.request.Request(base+path,data=body,headers=h,method='POST' if body else 'GET')
 try:
  with urllib.request.urlopen(req,timeout=25) as v:return v.status,v.read()
 except urllib.error.HTTPError as e:return e.code,e.read()
for label,base,token in [('reference',json.loads((E/'reference-live.json').read_text())['baseUrl'],'Basic '+base64.b64encode(b'admin:geoserver').decode()),('native',json.loads((E/'native-final-live.json').read_text())['baseUrl'],auth['admin'])]:
 # Configuration belongs only to our fixture; ensure COMPLETE after concurrent settings tests.
 req=urllib.request.Request(base+'/rest/services/wfs/settings.json',data=b'{"wfs":{"serviceLevel":"COMPLETE"}}',headers={'Authorization':token,'Content-Type':'application/json'},method='PUT');assert urllib.request.urlopen(req).status==200
 for version in ['1.0.0','1.1.0']:
  for op in ['GetFeature','GetFeatureWithLock']:
   name=label+'-'+version+'-'+op;status,b=call(base,'/wfs?SERVICE=WFS&VERSION='+version+'&REQUEST='+op+'&TYPENAME=qa:points&FEATUREID=points.1',token=token);(bodies/(name+'.bin')).write_bytes(b);root=ET.fromstring(b);point=next(n for n in root.iter() if n.tag=='{http://www.opengis.net/gml}Point');pos=next(n for n in point.iter() if n.tag.split('}')[-1] in ['coordinates','pos']);coords=[float(v) for v in pos.text.replace(',',' ').split()];expect=[127,37] if version=='1.0.0' else [37,127];assert status==200 and coords==expect,(name,status,coords)
   entry={'case':name,'status':status,'srsName':point.get('srsName'),'coordinates':coords,'pass':True};cases.append(entry)
   if op=='GetFeatureWithLock':
    lock=root.get('lockId');assert lock
    xml=f'<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs" service="WFS" version="{version}"><wfs:LockId>{lock}</wfs:LockId></wfs:Transaction>'.encode();s,b=call(base,'/wfs',xml,token);assert s==200
pg=json.loads((E/'database.json').read_text());cli=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'
def db():return subprocess.check_output([str(cli),'-X','-At','-h','127.0.0.1','-p',str(pg['port']),'-U','wfs_owner','-d','postgres','-c','SELECT id,name,ST_AsText(geom) FROM native.points ORDER BY id'],text=True)
base=json.loads((E/'native-final-live.json').read_text())['baseUrl'];before=db();headers={'x-tastegeo-edit-owner':'a'*64,'x-tastegeo-edit-digest':'b'*64,'x-tastegeo-edit-mode':'execute'}
for version,key in [('1.0.0','0c920bf5-79c4-4a31-9d06-5d450e468c31'),('1.1.0','0c920bf5-79c4-4a31-9d06-5d450e468c32'),('2.0.0','0c920bf5-79c4-4a31-9d06-5d450e468c33')]:
 ns='http://www.opengis.net/wfs/2.0' if version=='2.0.0' else 'http://www.opengis.net/wfs';xml=f'<wfs:Transaction xmlns:wfs="{ns}" service="WFS" version="{version}"/>'.encode();status,b=call(base,'/rest/feature-edit-operations/'+key,xml,auth['admin'],headers);(bodies/('broker-'+version+'.bin')).write_bytes(b);expected=503 if version=='2.0.0' else 400;assert status==expected,(version,status,b[:300]);assert version=='2.0.0' or b'RECOVERABLE_WFS_REQUIRES_VERSION_2' in b;assert db()==before;cases.append({'case':'broker-'+version,'status':status,'noDatabaseMutation':True,'pass':True})
(E/'gml-broker-results.json').write_text(json.dumps({'cases':cases,'pass':True,'scope':'Default legacy GML axis coordinates and WFS2-only recovery boundary; not whole GML schema or broker recovery end-to-end'},indent=2)+'\n');print('GML8 and broker3 PASS')
