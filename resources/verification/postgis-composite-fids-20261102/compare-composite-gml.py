"""Read-only GML identity/value audit against the frozen owned GeoServer."""
from pathlib import Path
import base64, hashlib, json, re, urllib.request, urllib.parse
import xml.etree.ElementTree as ET

E = Path(__file__).resolve().parent
n = json.loads((E/'native-live.json').read_text())
r = json.loads((E/'reference-live.json').read_text())
a = json.loads((E/'private/native/auth.json').read_text())
bases = {'native':n['baseUrl'], 'reference':r['baseUrl']}
assert all(base.startswith('http://127.0.0.1:') for base in bases.values())
headers = {'native':{'Authorization':'Bearer '+a['admin']}, 'reference':{'Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode()}}
prefix = 'composite-gml-' + n['nativeSha256'][:8]
target = E/(prefix+'.json')
assert not target.exists()
result = {'nativeSha256':n['nativeSha256'], 'reference':r, 'scope':'GML public FIDs, scalar text and geometry ordinates; not complete lexical XML parity', 'requests':[], 'cases':[], 'status':'RUNNING'}
def save(): target.write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
def expanded_geometry(element):
    if element is None: return None
    # Coordinate list separators differ between GML2 and GML3, not within a version.
    return {'tag':element.tag, 'attributes':dict(sorted(element.attrib.items())), 'text':(element.text or '').strip(), 'children':[expanded_geometry(c) for c in element]}
def features(raw, table):
    root = ET.fromstring(raw)
    assert not any(e.tag.split('}')[-1] in ['Exception','ServiceException'] for e in root.iter())
    rows = []
    for feature in root.iter():
        if feature.tag.split('}')[-1] != table: continue
        fid = next((value for key,value in feature.attrib.items() if key=='fid' or key.split('}')[-1]=='id'),None)
        assert fid
        props = []
        geometry = []
        for child in feature:
            if child.tag.split('}')[-1]=='boundedBy': continue
            if list(child): geometry.append({'property':child.tag,'value':expanded_geometry(child)})
            else: props.append({'property':child.tag,'text':child.text,'attributes':dict(sorted(child.attrib.items()))})
        rows.append({'id':fid,'featureName':feature.tag,'properties':props,'geometry':geometry})
    return sorted(rows,key=lambda row:row['id'])
try:
    for table,count in [('assets',4),('uuid_assets',2),('numeric_assets',2),('literal_assets',13)]:
        for version in ['1.0.0','1.1.0','2.0.0']:
            rows = {}
            for product,base in bases.items():
                params={'SERVICE':'WFS','REQUEST':'GetFeature','VERSION':version,'TYPENAMES' if version=='2.0.0' else 'TYPENAME':'qa:'+table}
                path='/ows?'+urllib.parse.urlencode(params)
                with urllib.request.urlopen(urllib.request.Request(base+path,headers=headers[product]),timeout=30) as response:
                    assert response.status==200
                    raw=response.read()
                name=prefix+'-'+str(len(result['requests']))+'.xml'
                assert not (E/name).exists()
                (E/name).write_bytes(raw)
                rows[product]=features(raw,table)
                assert len(rows[product])==count,(product,table,version,len(rows[product]))
                result['requests'].append({'product':product,'path':path,'body':name,'sha256':hashlib.sha256(raw).hexdigest()})
                save()
            ids_equal=[f['id'] for f in rows['native']]==[f['id'] for f in rows['reference']]
            result['cases'].append({'table':table,'version':version,'rows':count,'idsEqual':ids_equal,'expandedValuesEqual':rows['native']==rows['reference'],'native':rows['native'],'reference':rows['reference']})
            save()
    result['status']='PASS' if all(c['idsEqual'] and c['expandedValuesEqual'] for c in result['cases']) else 'DIFFERENCES_REQUIRING_REVIEW'
    save()
    print(json.dumps({'status':result['status'],'conditions':len(result['cases']),'idDifferences':sum(not c['idsEqual'] for c in result['cases']),'expandedValueDifferences':sum(not c['expandedValuesEqual'] for c in result['cases'])}))
except Exception as ex:
    result.update(status='FAILED',failureType=type(ex).__name__,failure=str(ex));save();raise
