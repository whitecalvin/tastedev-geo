from pathlib import Path
import json,xml.etree.ElementTree as ET,subprocess,urllib.request,urllib.parse
R=Path.cwd();E=Path(__file__).resolve().parent;pg=json.loads((E/'database.json').read_text());cli=R/'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe';cases=[];base=json.loads((E/'native-qualified-live.json').read_text())['baseUrl'];auth=json.loads((E/'native-qualified/auth.json').read_text())['admin']
for product,label,sc in [('reference','reference-qualified','reference'),('native','native-qualified','native')]:
 for version in ['1.0.0','1.1.0','2.0.0']:
  for name,db,schema,table in [('points','postgres',sc,'points'),('points_two','postgres',sc,'points_two'),('points_b','routed_second',sc+'_b','points')]:
   case=version+'-'+name+'-insert-admin';b=(E/(label+'-bodies')/(case+'.bin')).read_bytes();root=ET.fromstring(b);ids=[e.get('fid') or e.get('rid') for e in root.iter() if e.tag.split('}')[-1] in ['FeatureId','ResourceId']];assert len(ids)==1 and ids[0].startswith(name+'.'),(product,case,ids);fid=ids[0];numeric=fid[len(name)+1:];assert numeric.isdigit();query=f"SELECT row_to_json(t) FROM (SELECT id,name FROM {schema}.{table} WHERE id={numeric})t";row=json.loads(subprocess.check_output([str(cli),'-X','-At','-h','127.0.0.1','-p',str(pg['port']),'-U','wfs_owner','-d',db,'-c',query],text=True));assert row['name']==case+'-qualified';record={'product':product,'case':case,'fidMatchesTargetDatabase':True,'pass':True}
   if product=='native':
    q={'SERVICE':'WFS','REQUEST':'GetFeature','VERSION':version,'OUTPUTFORMAT':'application/json',('TYPENAMES' if version=='2.0.0' else 'TYPENAME'):'qa:'+name,('RESOURCEID' if version=='2.0.0' else 'FEATUREID'):fid};req=urllib.request.Request(base+'/wfs?'+urllib.parse.urlencode(q),headers={'Authorization':auth})
    with urllib.request.urlopen(req,timeout=20) as v:body=v.read();assert v.status==200
    data=json.loads(body);assert len(data['features'])==1 and data['features'][0]['id']==fid and data['features'][0]['properties']['name']==row['name'];record['nativeGetFeatureRoundtrip']=True
   cases.append(record)
(E/'fid-roundtrip-results.json').write_text(json.dumps({'cases':cases,'pass':True,'databaseFidChecks':18,'nativeHttpReads':9,'scope':'Both response FIDs match their actual target DB row; Native HTTP GetFeature roundtrip verified for9. Reference HTTP read on these9 cases not rerun; its captured response and owned DB row verified.'},indent=2)+'\n');print('FID18 and Native HTTP read9 PASS')
