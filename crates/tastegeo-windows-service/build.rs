fn main() {
    embed_windows_resources();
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
        .set("FileDescription", "TASTEGEO Service");
    resource
        .compile()
        .expect("failed to compile TASTEGEO Windows resources");
}
