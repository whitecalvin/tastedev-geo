from pathlib import Path
import subprocess,sys
E=Path(__file__).resolve().parent
text=(E/'run-bounded-declarations.py').read_text(encoding='utf-8').replace('declarations-bounded','declarations-exposed').replace('declaration-bounded-bodies','declaration-exposed-bodies')
text=text.replace("text=text.replace(old,", "text=text.replace(old,")
needle="(E/'verify-declarations-exposed.py').write_text(text,encoding='utf-8')"
insert="""text=text.replace(\"assert call('native',store,'PUT',{'dataStore':{'name':'NaturalEarth','type':'GeoPackage','connectionParameters':{'exposePrimaryKeys':True}}})[0]==200\",\"status,h,b=call('native',store);assert status==200 and json.loads(b)['dataStore']['connectionParameters']['exposePrimaryKeys'] is True,(status,b[:300])\")
"""
assert needle in text
text=text.replace(needle,insert+needle)
needle="start('native-declarations-exposed.py',['fixed'],'native-declarations-exposed-live.json')"
insert="""req=urllib.request.Request(base+'/rest/workspaces/ne/datastores/NaturalEarth.json',headers={'Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode()})
 with urllib.request.urlopen(req,timeout=30) as r:detail=json.load(r)['dataStore']
 params={x['@key']:x.get('$','') for x in detail['connectionParameters']['entry']};params['Expose primary keys']='true'
 req=urllib.request.Request(base+'/rest/workspaces/ne/datastores/NaturalEarth.json',data=json.dumps({'dataStore':{'name':'NaturalEarth','connectionParameters':params}}).encode(),headers={'Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode(),'Content-Type':'application/json'},method='PUT')
 with urllib.request.urlopen(req,timeout=30) as r:assert r.status==200
 """
assert needle in text
text=text.replace(needle,insert+needle).replace("save(E/'seeded-runtime-attempt.json',records)","save(E/'bounded-runtime-attempt.json',records)")
(E/'run-exposed-declarations.py').write_text(text,encoding='utf-8')
sys.exit(subprocess.call([sys.executable,'-B',str(E/'run-exposed-declarations.py')]))
