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

fn rust_usize_literal(value: usize) -> String {
    let digits = value.to_string();
    let mut literal = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            literal.push('_');
        }
        literal.push(digit);
    }
    literal
}

fn main() {
    embed_windows_resources();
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
    let mut blob = Vec::new();
    let mut records = Vec::with_capacity(paths.len());
    for path in paths {
        let bytes = fs::read(schema_root.join(&path))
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
        total_bytes = total_bytes
            .checked_add(u64::try_from(bytes.len()).expect("schema size must fit u64"))
            .expect("embedded schema byte count overflow");
        let start = blob.len();
        blob.extend_from_slice(&bytes);
        records.push((path, start, blob.len()));
    }
    assert!(
        total_bytes <= 2 * 1024 * 1024,
        "embedded schema inventory exceeds its aggregate size limit"
    );

    let mut generated = String::from(
        "pub(crate) fn get(path: &str) -> Option<&'static [u8]> {\n    match path {\n",
    );
    for (path, start, end) in records {
        let start = rust_usize_literal(start);
        let end = rust_usize_literal(end);
        writeln!(
            generated,
            "        {path:?} => Some(&BYTES[{start}..{end}]),"
        )
        .expect("write generated schema arm");
    }
    generated.push_str("        _ => None,\n    }\n}\n");

    let output_directory = PathBuf::from(env::var_os("OUT_DIR").expect("build output directory"));
    fs::write(output_directory.join("embedded_schemas.bin"), blob)
        .expect("write embedded schema bytes");
    fs::write(output_directory.join("embedded_schemas.rs"), generated)
        .expect("write embedded schema inventory");
}

/// 작업 관리자 · 탐색기 · 서비스 목록에 제품 아이콘과 이름이 보이도록 Windows 실행 파일에 아이콘과 버전 정보를 심는다
/// (없으면 빈 창 아이콘으로 보였다).
fn embed_windows_resources() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let ico = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packaging/windows/tastegeo.ico");
    println!("cargo:rerun-if-changed={}", ico.display());
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon(ico.to_string_lossy().as_ref())
        .set("ProductName", "TASTEGEO")
        .set("FileDescription", "TASTEGEO Server");
    resource
        .compile()
        .expect("failed to compile TASTEGEO Windows resources");
}
