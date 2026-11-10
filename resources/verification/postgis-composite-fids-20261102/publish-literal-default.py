from pathlib import Path
import hashlib, json, urllib.request, urllib.error

E = Path(__file__).resolve().parent
live = json.loads((E/'native-live.json').read_text())
auth = json.loads((E/'private/native/auth.json').read_text())
base = live['baseUrl']
assert base.startswith('http://127.0.0.1:')
path = '/rest/workspaces/qa/datastores/composite_visibility_20261103/featuretypes'
headers = {'Authorization': 'Bearer '+auth['admin'], 'Content-Type': 'application/json'}
try:
    with urllib.request.urlopen(urllib.request.Request(base+path+'/literal_default_assets.json', headers=headers)) as response:
        resource = json.load(response)['featureType']
        assert resource['name'] == resource['nativeName'] == 'literal_default_assets'
        status = 200
except urllib.error.HTTPError as error:
    assert error.code == 404
    body = json.dumps({'featureType': {'name': 'literal_default_assets', 'nativeName': 'literal_default_assets', 'srs': 'EPSG:4326'}}).encode()
    with urllib.request.urlopen(urllib.request.Request(base+path+'.json', data=body, headers=headers, method='POST')) as response:
        status = response.status
        assert status == 201
(E/'literal-default-publication.json').write_text(json.dumps({'status': status, 'nativeSha256': live['nativeSha256'], 'ownedOnly': True})+'\n')
print('Owned default-key fixture published; existing catalog preserved')
