use super::*;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
#[ignore = "Subprocess worker, exercised by the crash recovery parent tests"]
fn hot_journal_worker() {
    let Some(path) = std::env::var_os("TASTEGEO_GPKG_CRASH_PATH") else {
        return;
    };
    let ready = std::env::var_os("TASTEGEO_GPKG_CRASH_READY").unwrap();
    let db = Connection::open(path).unwrap();
    if std::env::var_os("TASTEGEO_GPKG_CRASH_WAL").is_some() {
        db.execute_batch("PRAGMA wal_autocheckpoint=0;").unwrap();
    }
    db.execute_batch(
        "PRAGMA synchronous=FULL; PRAGMA cache_size=8; BEGIN IMMEDIATE;
        UPDATE roads SET name='uncommitted-crash' WHERE fid=1;
        INSERT INTO crash_spill(payload) VALUES(zeroblob(3145728));",
    )
    .unwrap();
    if std::env::var_os("TASTEGEO_GPKG_CRASH_WAL").is_some() {
        db.execute("INSERT INTO tastegeo_edit_receipts VALUES('wal-crash',?1,'account-A','digest','uncommitted-result')",[GENERATION]).unwrap();
    }
    std::fs::write(ready, b"uncommitted spill").unwrap();
    loop {
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn crash(path: &Path) {
    let ready = path.with_extension("ready");
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "--ignored",
            "--exact",
            "editing::tests::crash_tests::hot_journal_worker",
        ])
        .env("TASTEGEO_GPKG_CRASH_PATH", path)
        .env("TASTEGEO_GPKG_CRASH_READY", &ready)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    let mut child = command.spawn().unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    while !ready.exists() && Instant::now() < deadline && child.try_wait().unwrap().is_none() {
        std::thread::sleep(Duration::from_millis(10));
    }
    let observed = ready.exists();
    let _ = child.kill();
    child.wait().unwrap();
    assert!(observed, "SQLite crash worker failed to spill");
    let journal = std::fs::read(path.with_file_name(format!(
        "{}-journal",
        path.file_name().unwrap().to_string_lossy()
    )))
    .unwrap();
    assert_eq!(
        &journal[..8],
        &[0xd9, 0xd5, 0x05, 0xf9, 0x20, 0xa1, 0x63, 0xd7]
    );
    assert!(std::fs::metadata(path).unwrap().len() > 2 * 1024 * 1024);
}

fn spill_table(path: &Path) {
    let db = Connection::open(path).unwrap();
    db.execute_batch("CREATE TABLE crash_spill(id INTEGER PRIMARY KEY,payload BLOB)")
        .unwrap();
}

#[tokio::test]
async fn prepared_crash_recovery_uses_the_last_commit_and_refuses_a_different_external_generation()
{
    let (_directory, path, store) = prepared();
    drop(store);
    spill_table(&path);
    let committed = std::fs::read(&path).unwrap();
    crash(&path);
    let hot = std::fs::read(&path).unwrap();
    assert_ne!(hot, committed);
    assert!(GeoPackageStore::open(&path).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), hot);
    assert!(EditableGeoPackageStore::open(&path, "1d6e8c6c-8681-4bf4-a78d-099900000001").is_err());
    assert_eq!(std::fs::read(&path).unwrap(), hot);
    let recovered = EditableGeoPackageStore::open(&path, GENERATION).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), committed);
    let rows: Vec<_> = recovered
        .query(&context(), query(None))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(rows.len(), 32);
    let db = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    for table in ["crash_spill", "tastegeo_edit_receipts"] {
        assert_eq!(
            db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
    }
}

#[test]
fn an_unprepared_crashed_file_is_never_recovered_or_adopted_by_guessing_a_fence() {
    let (_directory, path) = crate::tests::fixture();
    spill_table(&path);
    crash(&path);
    let hot = std::fs::read(&path).unwrap();
    assert!(EditableGeoPackageStore::prepare(&path, GENERATION).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), hot);
}
