from pathlib import Path
import hashlib,json,zipfile,sys
BASE=Path(__file__).resolve().parent
ROOT=BASE.parents[2]
manifest=json.loads((BASE/'manifest.json').read_text('utf-8'))
archive=BASE/manifest['archive']
assert hashlib.sha256(archive.read_bytes()).hexdigest()==manifest['archiveSha256']
with zipfile.ZipFile(archive) as z:
 assert set(z.namelist())==set(manifest['entries'])
 for name,entry in manifest['entries'].items():
  target=(ROOT/name).resolve()
  assert target.is_relative_to(ROOT.resolve()) and name.startswith('resources/verification/')
  data=z.read(name)
  assert len(data)==entry['bytes'] and hashlib.sha256(data).hexdigest()==entry['sha256']
  if '--restore' in sys.argv:
   if target.exists():
    assert hashlib.sha256(target.read_bytes()).hexdigest()==entry['sha256'], 'Existing evidence differs: '+name
   else:
    target.parent.mkdir(parents=True,exist_ok=True)
    with target.open('xb') as f:f.write(data)
print('Original evidence archive verified: '+str(manifest['count'])+' files'+('; missing originals restored, existing files unchanged' if '--restore' in sys.argv else '; no files written'))
