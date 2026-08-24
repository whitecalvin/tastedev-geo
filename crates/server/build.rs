use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::{Component, Path, PathBuf};

fn collect_schema_paths(root: &Path, directory: &Path, paths: &mut Vec<String>) {
    let mut entries = fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("failed to read embedded schema directory: {error}"))
        .collect::<Result<Vec<_>, _>>()
        .unwrap_or_else(|error| panic!("failed to enumerate embedded schemas: {error}"));
    entries.sort_by_key(std::fs::DirEntry::file_name);

    for entry in entries {
        let file_type = entry
            .file_type()
            .unwrap_or_else(|error| panic!("failed to inspect embedded schema entry: {error}"));
        assert!(
            !file_type.is_symlink(),
            "embedded schema tree must not contain symbolic links"
        );
        let path = entry.path();
        if file_type.is_dir() {
            collect_schema_paths(root, &path, paths);
        } else if file_type.is_file() && path.extension().is_some_and(|value| value == "xsd") {
            let relative = path
                .strip_prefix(root)
                .expect("embedded schema path must remain below its root");
            if relative
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
            {
                panic!("embedded schema path is not normalized");
            }
            paths.push(relative.to_string_lossy().replace('\\', "/"));
        }
    }
}

fn main() {
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("manifest directory"));
    let schema_root = manifest.join("schemas");
    println!("cargo:rerun-if-changed={}", schema_root.display());

    let mut paths = Vec::new();
    collect_schema_paths(&schema_root, &schema_root, &mut paths);
    paths.sort();
    assert_eq!(
        paths.len(),
        66,
        "embedded schema inventory must contain exactly 66 files"
    );
    let mut total_bytes = 0_u64;
    for path in &paths {
        let bytes = fs::read(schema_root.join(path))
            .unwrap_or_else(|error| panic!("failed to read embedded schema {path}: {error}"));
        assert!(
            !bytes.is_empty() && bytes.len() <= 256 * 1024,
            "embedded schema {path} exceeds its bounded size"
        );
        let text = String::from_utf8_lossy(&bytes).to_ascii_lowercase();
        assert!(
            !text.contains("<!doctype") && !text.contains("<!entity"),
            "embedded schema {path} contains a prohibited declaration"
        );
        total_bytes += u64::try_from(bytes.len()).expect("schema size must fit u64");
    }
    assert!(
        total_bytes <= 2 * 1024 * 1024,
        "embedded schema inventory exceeds its aggregate size limit"
    );

    let mut generated = String::from(
        "pub(crate) fn get(path: &str) -> Option<&'static [u8]> {\n    match path {\n",
    );
    for path in paths {
        writeln!(
            generated,
            "        {path:?} => Some(&include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/schemas/{path}\"))[..]),"
        )
        .expect("write generated schema arm");
    }
    generated.push_str("        _ => None,\n    }\n}\n");

    let output = PathBuf::from(env::var_os("OUT_DIR").expect("build output directory"))
        .join("embedded_schemas.rs");
    fs::write(output, generated).expect("write embedded schema inventory");
}
