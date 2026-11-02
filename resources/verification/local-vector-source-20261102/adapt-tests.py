"""Keep value/index assertions while opening a new source generation after edits."""
from pathlib import Path
import hashlib,json
R=Path.cwd();E=Path(__file__).resolve().parent;p=R/'crates/tastegeo-store-geopackage/src/lib.rs'
raw=p.read_bytes();prefix,tests=raw.split(b'#[cfg(test)]',1);before=hashlib.sha256(raw).hexdigest()
assert json.loads((E/'debug-gate.json').read_text(encoding='utf-8'))['inputs'][p.relative_to(R).as_posix()]==before
(E/'source-before-fixture-adjustment.rs').write_bytes(raw)
t=tests.decode().replace('\r\n','\n')
def edit(name,next_name,old,new):
 global t
 start=t.index('async fn '+name);end=t.index(next_name,start)
 body=t[start:end];assert body.count(old)==1,(name,old)
 t=t[:start]+body.replace(old,new,1)+t[end:]
edit('rejects_non_finite_and_invalid_temporal_rows','async fn rejects_ewkb_payload',
 '        drop(connection);\n        assert_eq!(\n            store\n                .query(&QueryContext::new("gpkg-non-finite",',
 '        drop(connection);\n        assert!(store.schema(&QueryContext::new("changed-temporal-source",1), "roads").await.is_err());\n        let store = GeoPackageStore::open(&path).unwrap();\n        assert_eq!(\n            store\n                .query(&QueryContext::new("gpkg-non-finite",')
edit('rejects_out_of_range_boolean_integer_and_float_values','fn accepts_only_exactly',
 '        let store = GeoPackageStore::open(&path).unwrap();\n','')
edit('rejects_out_of_range_boolean_integer_and_float_values','fn accepts_only_exactly',
 '            drop(connection);\n            assert_eq!',
 '            drop(connection);\n            let store = GeoPackageStore::open(&path).unwrap();\n            assert_eq!')
edit('validates_declared_z_dimension_including_empty_geometry','async fn validates_declared_geometry_type',
 '        assert_eq!(\n            mandatory\n                .query(&QueryContext::new("gpkg-z-required-2d",',
 '        assert!(mandatory.schema(&QueryContext::new("changed-z-source",1), "roads").await.is_err());\n        let mandatory=GeoPackageStore::open(&path).unwrap();\n        assert_eq!(\n            mandatory\n                .query(&QueryContext::new("gpkg-z-required-2d",')
edit('bbox_uses_decoded_geometry_when_rtree_is_stale_or_missing','fn complete_rtree_fixture',
 '        let stale = stale_store\n',
 '        assert!(stale_store.query(&QueryContext::new("changed-index-source",1),query.clone()).await.is_err());\n        let stale_store=GeoPackageStore::open(&path).unwrap();\n        let stale = stale_store\n')
if b'\r\n' in tests:t=t.replace('\n','\r\n')
p.write_bytes(prefix+b'#[cfg(test)]'+t.encode())
assert p.read_bytes().split(b'#[cfg(test)]',1)[0]==prefix
(E/'debug-fixture-resume.json').write_text(json.dumps({'beforeSourceSha256':before,'beforeCopy':'source-before-fixture-adjustment.rs','afterSourceSha256':hashlib.sha256(p.read_bytes()).hexdigest(),
 'productionPrefixSha256':hashlib.sha256(prefix).hexdigest(),'productionBytesIdentical':True,'changes':'Only cfg(test) fixtures; preserve all existing row/value/geometry/index checks after explicit reopen. Source generation denial assertions added. New WAL integration test is separate.',
 'reusedDebugServerPassed':302,'reusedDebugApiPassed':21,'next':'Run full GeoPackage/Shapefile Debug including new WAL target, strict lint and current Release tests/build. Do not recompile unchanged application production code for cfg(test)-only adjustments.'},indent=2)+'\n',encoding='utf-8',newline='\n')
print('Four cfg(test) fixture generations adapted; production prefix byte-identical.',flush=True)
