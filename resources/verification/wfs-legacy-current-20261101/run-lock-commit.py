from pathlib import Path
import base64,json,os,subprocess,sys,urllib.request
R=Path.cwd();E=Path(__file__).resolve().parent;d=json.loads((E/'private/environment.json').read_text());auth=json.loads((E/'native-write-current/auth.json').read_text());native=json.loads((E/'native-write-current-live.json').read_text())['baseUrl'];reference=json.loads((E/'reference-live.json').read_text())['baseUrl'];cli=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe';env={k:v for k,v in os.environ.items() if not k.startswith(('PG','POSTGIS','TASTEGEO','GEOSERVER'))}
assert subprocess.check_output([str(cli),'-X','-At','-h','127.0.0.1','-p',str(d['port']),'-U','life_owner','-d',d['database'],'-c','SELECT marker FROM public.test_environment'],env=env,text=True).strip()==d['workflowMarker']
proof=[]
for product,base,reader in [('native',native,auth['reader']),('reference',reference,'Basic '+base64.b64encode(b'reader:isolated-reader-only').decode())]:
    req=urllib.request.Request(base+'/wfs?SERVICE=WFS&VERSION=1.1.0&REQUEST=GetFeature&TYPENAME=qa:points&OUTPUTFORMAT=application/json',headers={'Authorization':reader})
    with urllib.request.urlopen(req,timeout=20) as r:body=json.loads(r.read());assert r.status==200 and body['type']=='FeatureCollection' and len(body['features'])>=1
    proof.append({'product':product,'readerAuthenticatedRead':200,'featureDataReadable':True})
(E/'reader-preflight.json').write_text(json.dumps(proof,indent=2)+'\n')


for product,base,args in [('reference',reference,[]),('native',native,[auth['admin'],auth['reader']])]:
 with (E/(product+'-lock-commit.log')).open('wb') as f:p=subprocess.run([sys.executable,'-B',str(E/'lock-commit.py'),base,product+'-lock-commit',*args],env=env,stdout=f,stderr=subprocess.STDOUT)
 assert p.returncode==0,product+' extra failed; inspect log'
 result=json.loads((E/(product+'-lock-commit.json')).read_text());assert not result.get('functionalFailures'),result.get('functionalFailures')
 print(product,'lock-commit',result['count'],'PASS',flush=True)
