from pathlib import Path
import base64,json,urllib.request,urllib.error
E=Path(__file__).resolve().parent;auth=json.loads((E/'native-write-current/auth.json').read_text());pairs=[('reference',json.loads((E/'reference-live.json').read_text())['baseUrl'],'Basic '+base64.b64encode(b'admin:geoserver').decode()),('native',json.loads((E/'native-write-current-live.json').read_text())['baseUrl'],auth['admin'])];cases=[]
def call(base,authorization,method='GET',body=None,ctype='application/json'):
    suffix='.xml' if ctype=='application/xml' else '.json'
    req=urllib.request.Request(base+'/rest/services/wfs/settings'+suffix,data=body,headers={'Authorization':authorization,'Content-Type':ctype},method=method)
    try:
        with urllib.request.urlopen(req,timeout=20) as r:return r.status,r.read()
    except urllib.error.HTTPError as e:return e.code,e.read()
for product,base,admin in pairs:
    for level in ['BASIC','TRANSACTIONAL','COMPLETE']:
        status,b=call(base,admin,'PUT',('<wfs><serviceLevel>'+level+'</serviceLevel></wfs>').encode(),'application/xml');assert status==200,(product,level,status)
        status,b=call(base,admin);obj=json.loads(b)['wfs'];assert status==200 and obj['serviceLevel']==level
        assert call(base,admin,'PUT',b'{"wfs":{"title":"Partial title update"}}')[0]==200
        assert json.loads(call(base,admin)[1])['wfs']['serviceLevel']==level
        before=call(base,admin)[1];status,b=call(base,admin,'PUT',b'<wfs><serviceLevel>INVALID</serviceLevel></wfs>','application/xml');assert status==(400 if product=='native' else 500),(product,status)
        (E/(product+'-'+level+'-invalid-settings.bin')).write_bytes(b)
        assert call(base,admin)[1]==before
        cases.append({'product':product,'level':level,'xmlSettingReadback':True,'partialUpdatePreservedLevel':True,'invalidXmlRefused':status,'invalidInputPreservedSettings':True});print(product,level,'XML/partial/invalid PASS',flush=True)
    assert call(base,admin,'PUT',b'{"wfs":{"serviceLevel":"COMPLETE","title":"Global policy"}}')[0]==200
(E/'settings-xml-results.json').write_text(json.dumps({'cases':cases,'scope':'Three global levels per product: XML input, JSON readback, partial-update preservation and invalid-input no-change.'},indent=2)+'\n')
