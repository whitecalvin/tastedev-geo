"""Verify the exact pre-fix WFS source before reusing unaffected producer gates."""
from pathlib import Path
import hashlib, json

R = Path.cwd()
E = Path(__file__).resolve().parent
old_hash = '14d6cf92151b01db8714906dc60fb6845dcf56b7095d14c53d35020034ec91f9'
path = E/f'artifact-{old_hash}.json'
old = json.loads((path if path.exists() else E/'artifact.json').read_text())
assert old['sha256'] == old_hash
source = 'crates/tastegeo-wfs/src/lib.rs'
current_bytes = (R/source).read_bytes()
current = current_bytes.decode('utf-8').replace('\r\n','\n')
reconstructed = current.replace(
    '    // The discovered/published XSD sequence is also the GML instance sequence.\n    for attribute in &schema.attributes {',
    '    for attribute in ordered_gml_attributes(schema, plan.version) {',1)
reconstructed = reconstructed.replace(
    '        let uses_gml_intrinsics = schema_uses_gml_intrinsics(&feature_type.schema);\n        for attribute in &feature_type.schema.attributes {',
    '        let attributes = ordered_gml_attributes(&feature_type.schema, version);\n        let uses_gml_intrinsics = schema_uses_gml_intrinsics(&feature_type.schema);\n        for attribute in attributes {',1)
start = reconstructed.index('    #[test]\n    fn schema_and_gml_keep_declared_property_order_when_geometry_is_last()')
end = reconstructed.index('    fn catalog() -> WfsCatalog {',start)
reconstructed = reconstructed[:start]+reconstructed[end:]
helper = '''fn ordered_gml_attributes(
    schema: &FeatureType,
    version: Version,
) -> Vec<&tastegeo_datastore_api::AttributeDescriptor> {
    let preserves_declared_order = schema_uses_gml_intrinsics(schema)
        || (version == V100
            && schema
                .attributes
                .iter()
                .any(|attribute| gml_100_global_property_reference(attribute).is_some()));
    if preserves_declared_order {
        return schema.attributes.iter().collect();
    }
    let geometry_name = schema.geometry_attribute.as_deref();
    schema
        .attributes
        .iter()
        .filter(|attribute| Some(attribute.name.as_str()) == geometry_name)
        .chain(
            schema
                .attributes
                .iter()
                .filter(|attribute| Some(attribute.name.as_str()) != geometry_name),
        )
        .collect()
}

'''
reconstructed = reconstructed.replace('fn gml_intrinsic_property(name: &str) -> bool {',helper+'fn gml_intrinsic_property(name: &str) -> bool {',1)
expected = old['source'][source]
variants = [reconstructed.encode(),reconstructed.replace('\n','\r\n').encode()]
matched = next((data for data in variants if hashlib.sha256(data).hexdigest()==expected),None)
assert matched is not None, 'Preimage could not be reconstructed exactly; do not assert disjoint source reuse'
snapshot = E/'wfs-before-declared-order-14d6cf92.rs'
if snapshot.exists():
    assert snapshot.read_bytes() == matched
else:
    snapshot.write_bytes(matched)
changed = [name for name,digest in old['source'].items() if (R/name).is_file() and hashlib.sha256((R/name).read_bytes()).hexdigest()!=digest]
assert changed == [source], changed
record = {'status':'EXACT_PREIMAGE_AND_BOUNDED_CHANGE_VERIFIED','beforeNative':old_hash,'beforeSource':source,'beforeSha256':expected,'beforeSnapshot':snapshot.name,'afterSha256':hashlib.sha256(current_bytes).hexdigest(),'allOtherNativeSourceInputsUnchanged':len(old['source'])-1,'changedProductionFunctions':['encode_gml_feature','describe_feature_type_with_identifiers'],'removedPrivateHelper':'ordered_gml_attributes','addedTest':'schema_and_gml_keep_declared_property_order_when_geometry_is_last','reuseBoundary':'Catalog mutation, routing, PostGIS identity/SQL, recovery and permissions unchanged. Old whole Debug1226 stays pre-format-fix; current WFS/Server protocol gates qualify the changed paths.'}
(E/'order-source-reuse.json').write_text(json.dumps(record,indent=2)+'\n',encoding='utf-8',newline='\n')
print('Pre-fix WFS source reconstructed to immutable candidate hash; only GML/XSD ordering and new regression differ.')
