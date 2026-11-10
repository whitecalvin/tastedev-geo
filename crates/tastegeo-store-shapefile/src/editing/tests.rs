use super::ledger;
use crate::ShapefileStore;
use std::path::{Path, PathBuf};
use tastegeo_datastore_api::{EditIntent, StoreError};
use tokio_util::sync::CancellationToken;

#[path = "recovery_tests.rs"]
mod recovery_contract;

#[path = "encoding_write_tests.rs"]
mod encoded_fields;

#[path = "dimension_write_tests.rs"]
mod dimensions;

fn fixture() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rows.shp");
    let fields = shapefile::dbase::TableWriterBuilder::new()
        .add_character_field("label".try_into().unwrap(), 24);
    let mut writer = shapefile::Writer::from_path(&path, fields).unwrap();
    let mut record = shapefile::dbase::Record::default();
    record.insert(
        "label".into(),
        shapefile::dbase::FieldValue::Character(Some("before".into())),
    );
    writer
        .write_shape_and_record(&shapefile::Point::new(1.0, 2.0), &record)
        .unwrap();
    drop(writer);
    std::fs::write(path.with_extension("prj"),r#"GEOGCS["WGS 84",DATUM["WGS_1984",SPHEROID["WGS 84",6378137,298.257223563]],PRIMEM["Greenwich",0],UNIT["degree",0.0174532925199433],AUTHORITY["EPSG","4326"]]"#).unwrap();
    (dir, path)
}
fn intent() -> EditIntent {
    EditIntent {
        generation: "11111111-1111-4111-8111-111111111111".into(),
        key: "original-key".into(),
        scope: "alice/connection-a".into(),
        digest: "a".repeat(64),
    }
}
fn staged(shape: &Path) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("rows.shp");
    for ext in ["shp", "shx", "dbf", "prj"] {
        std::fs::copy(shape.with_extension(ext), dest.with_extension(ext)).unwrap();
    }
    let mut dbf = std::fs::read(dest.with_extension("dbf")).unwrap();
    let header = usize::from(u16::from_le_bytes([dbf[8], dbf[9]]));
    dbf[header + 1..header + 7].copy_from_slice(b"after ");
    std::fs::write(dest.with_extension("dbf"), dbf).unwrap();
    (dir, dest)
}

#[test]
fn decision_rolls_back_images_and_receipt_without_touching_raw_files() {
    let (_dir, shape) = fixture();
    let intent = intent();
    let token = CancellationToken::new();
    ledger::prepare(&shape, &intent.generation).unwrap();
    let before = ledger::manifest(&shape, &token).unwrap();
    let (_staged, next) = staged(&shape);
    let c = ledger::connection(&ledger::path(&shape), true).unwrap();
    let expected = ledger::state(&c, &shape).unwrap();
    c.execute_batch("BEGIN IMMEDIATE").unwrap();
    ledger::decide(
        &c,
        &shape,
        &expected,
        &next,
        &intent,
        r#"{"updated":1}"#,
        &token,
    )
    .unwrap();
    assert!(ledger::receipt(&c, &intent).unwrap().is_some());
    c.execute_batch("ROLLBACK").unwrap();
    assert!(ledger::receipt(&c, &intent).unwrap().is_none());
    assert_eq!(ledger::state(&c, &shape).unwrap(), expected);
    assert_eq!(ledger::manifest(&shape, &token).unwrap(), before);
}

#[test]
fn committed_decision_blocks_reads_until_published_and_keeps_original_receipt() {
    let (dir, shape) = fixture();
    let intent = intent();
    let token = CancellationToken::new();
    let old_reader = ShapefileStore::open_within(dir.path(), &shape).unwrap();
    ledger::prepare(&shape, &intent.generation).unwrap();
    assert!(old_reader.control.verify(&token).is_err());
    let prepared = ShapefileStore::open_within(dir.path(), &shape).unwrap();
    let before = ledger::manifest(&shape, &token).unwrap();
    let (_staged, next) = staged(&shape);
    let expected_next = ledger::manifest(&next, &token).unwrap();
    let c = ledger::connection(&ledger::path(&shape), true).unwrap();
    let expected = ledger::state(&c, &shape).unwrap();
    c.execute_batch("BEGIN IMMEDIATE").unwrap();
    ledger::decide(
        &c,
        &shape,
        &expected,
        &next,
        &intent,
        r#"{"updated":1}"#,
        &token,
    )
    .unwrap();
    c.execute_batch("COMMIT").unwrap();
    drop(c);
    assert_eq!(ledger::manifest(&shape, &token).unwrap(), before);
    assert!(ShapefileStore::open_within(dir.path(), &shape).is_err());
    assert!(prepared.control.verify(&token).is_err());
    // A fresh connection represents resuming after loss of the committing process.
    let c = ledger::connection(&ledger::path(&shape), true).unwrap();
    assert_eq!(
        ledger::receipt(&c, &intent).unwrap().unwrap().result,
        r#"{"updated":1}"#
    );
    let mut other = intent.clone();
    other.scope = "bob/connection-a".into();
    assert!(matches!(
        ledger::receipt(&c, &other),
        Err(StoreError::TransactionConflict)
    ));
    c.execute_batch("BEGIN IMMEDIATE").unwrap();
    ledger::publish(&c, &shape, &intent.generation).unwrap();
    c.execute_batch("COMMIT").unwrap();
    assert_eq!(ledger::manifest(&shape, &token).unwrap(), expected_next);
    ShapefileStore::open_within(dir.path(), &shape).unwrap();
    c.execute_batch("BEGIN IMMEDIATE").unwrap();
    let again = ledger::publish(&c, &shape, &intent.generation).unwrap();
    c.execute_batch("COMMIT").unwrap();
    assert!(again.published);
    assert_eq!(
        ledger::receipt(&c, &intent).unwrap().unwrap().result,
        r#"{"updated":1}"#
    );
    // A committed receipt is replay-only; it cannot authorize a second decision.
    c.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert!(ledger::decide(&c, &shape, &again, &next, &intent, "{}", &token).is_err());
    c.execute_batch("ROLLBACK").unwrap();
}

#[test]
fn publication_resumes_known_mixed_files_but_rejects_external_changes() {
    let (_dir, shape) = fixture();
    let intent = intent();
    let token = CancellationToken::new();
    ledger::prepare(&shape, &intent.generation).unwrap();
    let (_staged, next) = staged(&shape);
    let c = ledger::connection(&ledger::path(&shape), true).unwrap();
    let old = ledger::state(&c, &shape).unwrap();
    c.execute_batch("BEGIN IMMEDIATE").unwrap();
    ledger::decide(&c, &shape, &old, &next, &intent, "{}", &token).unwrap();
    c.execute_batch("COMMIT").unwrap();
    std::fs::write(shape.with_extension("cpg"), b"unrecognized").unwrap();
    c.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert!(ledger::publish(&c, &shape, &intent.generation).is_err());
    c.execute_batch("ROLLBACK").unwrap();
    assert_eq!(
        std::fs::read(shape.with_extension("cpg")).unwrap(),
        b"unrecognized"
    );
    std::fs::remove_file(shape.with_extension("cpg")).unwrap();
    // One new component and the remaining old components is a known interrupted publication.
    std::fs::copy(next.with_extension("dbf"), shape.with_extension("dbf")).unwrap();
    c.execute_batch("BEGIN IMMEDIATE").unwrap();
    ledger::publish(&c, &shape, &intent.generation).unwrap();
    c.execute_batch("COMMIT").unwrap();
    assert_eq!(
        ledger::manifest(&shape, &token).unwrap(),
        ledger::manifest(&next, &token).unwrap()
    );
}

#[test]
fn malformed_control_and_wrong_generation_are_rejected_without_repair() {
    let (_dir, shape) = fixture();
    let intent = intent();
    let token = CancellationToken::new();
    ledger::prepare(&shape, &intent.generation).unwrap();
    let before = ledger::manifest(&shape, &token).unwrap();
    assert!(ledger::prepare(&shape, "22222222-2222-4222-8222-222222222222").is_err());
    let c = ledger::connection(&ledger::path(&shape), true).unwrap();
    c.execute_batch(
        "PRAGMA ignore_check_constraints=ON;UPDATE tastegeo_shape_control SET published=2",
    )
    .unwrap();
    assert!(ledger::state(&c, &shape).is_err());
    assert_eq!(ledger::manifest(&shape, &token).unwrap(), before);
    c.execute_batch(
        "UPDATE tastegeo_shape_control SET published=1,manifest=CAST(zeroblob(65537) AS TEXT)",
    )
    .unwrap();
    assert!(ledger::state(&c, &shape).is_err());
}

#[tokio::test]
async fn cached_reader_cannot_query_during_or_after_a_different_bundle_decision() {
    use futures_util::TryStreamExt;
    use tastegeo_datastore_api::{Query, QueryContext, Value, VectorStore};
    let (dir, shape) = fixture();
    let intent = intent();
    let token = CancellationToken::new();
    ledger::prepare(&shape, &intent.generation).unwrap();
    let cached = ShapefileStore::open_within(dir.path(), &shape).unwrap();
    let (_staged, next) = staged(&shape);
    let c = ledger::connection(&ledger::path(&shape), true).unwrap();
    let expected = ledger::state(&c, &shape).unwrap();
    c.execute_batch("BEGIN IMMEDIATE").unwrap();
    ledger::decide(&c, &shape, &expected, &next, &intent, "{}", &token).unwrap();
    c.execute_batch("COMMIT").unwrap();
    drop(c);
    let query = Query {
        type_name: "rows".into(),
        properties: None,
        predicate: None,
        bbox: None,
        sort: vec![],
        offset: 0,
        limit: None,
    };
    let context = QueryContext::new("bundle-reader", 10);
    assert!(cached.query(&context, query.clone()).await.is_err());
    assert!(ledger::resume(&shape, "22222222-2222-4222-8222-222222222222").is_err());
    assert!(ShapefileStore::open_within(dir.path(), &shape).is_err());
    ledger::resume(&shape, &intent.generation).unwrap();
    assert!(cached.query(&context, query.clone()).await.is_err());
    let current = ShapefileStore::open_within(dir.path(), &shape).unwrap();
    let rows: Vec<_> = current
        .query(&context, query)
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].values["label"], Value::String("after".into()));
}

#[test]
fn cancelled_decision_leaves_no_receipt_or_changed_image() {
    let (_dir, shape) = fixture();
    let intent = intent();
    ledger::prepare(&shape, &intent.generation).unwrap();
    let (_staged, next) = staged(&shape);
    let c = ledger::connection(&ledger::path(&shape), true).unwrap();
    let expected = ledger::state(&c, &shape).unwrap();
    let token = CancellationToken::new();
    token.cancel();
    c.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert!(matches!(
        ledger::decide(&c, &shape, &expected, &next, &intent, "{}", &token),
        Err(StoreError::Cancelled)
    ));
    assert!(ledger::receipt(&c, &intent).unwrap().is_none());
    assert_eq!(ledger::state(&c, &shape).unwrap(), expected);
    c.execute_batch("ROLLBACK").unwrap();
}

#[tokio::test]
async fn bundle_codec_appends_updates_deletes_and_preserves_unchanged_record_bytes() {
    use futures_util::TryStreamExt;
    use std::collections::BTreeMap;
    use tastegeo_datastore_api::{Feature, Query, QueryContext, Value, VectorStore};
    let (dir, shape) = fixture();
    let token = CancellationToken::new();
    let original = ledger::manifest(&shape, &token).unwrap();
    let source = ShapefileStore::open_within(dir.path(), &shape).unwrap();
    let staged = tempfile::tempdir().unwrap();
    let appended = staged.path().join("rows.shp");
    let inserts = (2..=3)
        .map(|n| Feature {
            id: String::new(),
            values: BTreeMap::from([
                ("label".into(), Value::String(format!("row-{n}"))),
                (
                    "the_geom".into(),
                    Value::Geometry(crate::Geometry::Point(Some(crate::Coordinate::xy(
                        f64::from(n),
                        4.0,
                    )))),
                ),
            ]),
        })
        .collect::<Vec<_>>();
    assert_eq!(
        super::codec::rewrite(&source, &appended, &BTreeMap::new(), &inserts, &token).unwrap(),
        ["2", "3"]
    );
    assert_eq!(ledger::manifest(&shape, &token).unwrap(), original);
    let old_bytes = std::fs::read(&shape).unwrap();
    let new_bytes = std::fs::read(&appended).unwrap();
    assert_eq!(&old_bytes[100..], &new_bytes[100..old_bytes.len()]);
    let source = ShapefileStore::open_within(staged.path(), &appended).unwrap();
    let removed = tempfile::tempdir().unwrap();
    let path = removed.path().join("rows.shp");
    super::codec::rewrite(&source, &path, &BTreeMap::from([(1, None)]), &[], &token).unwrap();
    let source = ShapefileStore::open_within(removed.path(), &path).unwrap();
    let query = Query {
        type_name: "rows".into(),
        properties: None,
        predicate: None,
        bbox: None,
        sort: vec![],
        offset: 0,
        limit: None,
    };
    let context = QueryContext::new("codec", 10);
    let rows: Vec<_> = source
        .query(&context, query.clone())
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(
        rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
        ["1", "3"]
    );
    let updated = tempfile::tempdir().unwrap();
    let next = updated.path().join("rows.shp");
    super::codec::rewrite(
        &source,
        &next,
        &BTreeMap::from([(
            1,
            Some(BTreeMap::from([(
                "label".into(),
                Value::String("changed".into()),
            )])),
        )]),
        &[],
        &token,
    )
    .unwrap();
    let current = ShapefileStore::open_within(updated.path(), &next).unwrap();
    let rows: Vec<_> = current
        .query(&context, query)
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(rows[1].id, "3");
    assert_eq!(rows[1].values["label"], Value::String("changed".into()));
    let original_dbf = std::fs::read(path.with_extension("dbf")).unwrap();
    let updated_dbf = std::fs::read(next.with_extension("dbf")).unwrap();
    let header = usize::from(u16::from_le_bytes([original_dbf[8], original_dbf[9]]));
    assert_eq!(
        &original_dbf[header..header + 25],
        &updated_dbf[header..header + 25]
    );
}

#[tokio::test]
#[expect(
    clippy::too_many_lines,
    reason = "one end-to-end workflow proves commit, replay and rollback on the same prepared source"
)]
async fn public_transactions_commit_crud_and_scoped_result_and_rollback_private_changes() {
    use futures_util::TryStreamExt;
    use std::collections::BTreeMap;
    use tastegeo_datastore_api::{
        Feature, Query, QueryContext, TransactionMode, Value, VectorStore,
    };
    let (dir, shape) = fixture();
    let intent = intent();
    crate::EditableShapefileStore::prepare(dir.path(), "rows.shp", &intent.generation).unwrap();
    let store =
        crate::EditableShapefileStore::open_within(dir.path(), "rows.shp", &intent.generation)
            .unwrap();
    let mut c = QueryContext::new("public-shape", 20);
    c.recovery_generation = Some(intent.generation.clone());
    let query = Query {
        type_name: "rows".into(),
        properties: None,
        predicate: None,
        bbox: None,
        sort: vec![],
        offset: 0,
        limit: None,
    };
    let mut tx = store.begin(&c, TransactionMode::ReadWrite).await.unwrap();
    assert!(tx.claim_edit(&intent).await.unwrap().is_none());
    let feature = Feature {
        id: String::new(),
        values: BTreeMap::from([
            ("label".into(), Value::String("inserted".into())),
            (
                "the_geom".into(),
                Value::Geometry(crate::Geometry::Point(Some(crate::Coordinate::xy(
                    10.0, 20.0,
                )))),
            ),
        ]),
    };
    assert_eq!(tx.insert(&c, "rows", vec![feature]).await.unwrap(), ["2"]);
    tx.record_edit(&intent, r#"{"inserted":["2"]}"#)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let rows: Vec<_> = store
        .query(&c, query.clone())
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].values["label"], Value::String("inserted".into()));
    let mut replay = store.begin(&c, TransactionMode::ReadWrite).await.unwrap();
    assert_eq!(
        replay.claim_edit(&intent).await.unwrap().unwrap().result,
        r#"{"inserted":["2"]}"#
    );
    assert!(replay.delete(&c, query.clone()).await.is_err());
    replay.commit().await.unwrap();
    let mut other = store.begin(&c, TransactionMode::ReadWrite).await.unwrap();
    let mut bob = intent.clone();
    bob.scope = "bob".into();
    assert!(other.claim_edit(&bob).await.is_err());
    other.rollback().await.unwrap();
    let before = ledger::manifest(&shape, &CancellationToken::new()).unwrap();
    let mut rolled = store.begin(&c, TransactionMode::ReadWrite).await.unwrap();
    assert_eq!(
        rolled
            .update(
                &c,
                query.clone(),
                BTreeMap::from([("label".into(), Value::String("private".into()))])
            )
            .await
            .unwrap(),
        2
    );
    assert_eq!(rolled.delete(&c, query.clone()).await.unwrap(), 2);
    rolled.rollback().await.unwrap();
    assert_eq!(
        ledger::manifest(&shape, &CancellationToken::new()).unwrap(),
        before
    );
    let mut update = store.begin(&c, TransactionMode::ReadWrite).await.unwrap();
    assert_eq!(
        update
            .update(
                &c,
                query.clone(),
                BTreeMap::from([("label".into(), Value::String("saved".into()))])
            )
            .await
            .unwrap(),
        2
    );
    update.commit().await.unwrap();
    let rows: Vec<_> = store
        .query(&c, query.clone())
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert!(
        rows.iter()
            .all(|r| r.values["label"] == Value::String("saved".into()))
    );
    let mut delete = store.begin(&c, TransactionMode::ReadWrite).await.unwrap();
    assert_eq!(delete.delete(&c, query.clone()).await.unwrap(), 2);
    delete.commit().await.unwrap();
    let rows: Vec<_> = store
        .query(&c, query)
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(rows, [] as [tastegeo_datastore_api::Feature; 0]);
    let unfenced = QueryContext::new("unfenced", 10);
    assert!(
        store
            .begin(&unfenced, TransactionMode::ReadWrite)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn failed_public_write_cannot_commit_earlier_staged_changes_or_owner_bypass() {
    use std::collections::BTreeMap;
    use tastegeo_datastore_api::{Query, QueryContext, TransactionMode, Value, VectorStore};
    let (dir, path) = fixture();
    let intent = intent();
    crate::EditableShapefileStore::prepare(dir.path(), &path, &intent.generation).unwrap();
    let store =
        crate::EditableShapefileStore::open_within(dir.path(), &path, &intent.generation).unwrap();
    let mut c = QueryContext::new("failed-group", 10);
    c.recovery_generation = Some(intent.generation.clone());
    let token = CancellationToken::new();
    let before = ledger::manifest(&path, &token).unwrap();
    let q = Query {
        type_name: "rows".into(),
        properties: None,
        predicate: None,
        bbox: None,
        sort: vec![],
        offset: 0,
        limit: None,
    };
    let mut tx = store.begin(&c, TransactionMode::ReadWrite).await.unwrap();
    tx.update(
        &c,
        q.clone(),
        BTreeMap::from([("label".into(), Value::String("staged".into()))]),
    )
    .await
    .unwrap();
    assert!(
        tx.update(
            &c,
            q.clone(),
            BTreeMap::from([("label".into(), Value::String("x".repeat(25)))])
        )
        .await
        .is_err()
    );
    assert!(tx.commit().await.is_err());
    assert_eq!(ledger::manifest(&path, &token).unwrap(), before);
    let mut saved = store.begin(&c, TransactionMode::ReadWrite).await.unwrap();
    saved.claim_edit(&intent).await.unwrap();
    saved.record_edit(&intent, "{}").await.unwrap();
    saved.commit().await.unwrap();
    let mut bob = intent.clone();
    bob.scope = "bob".into();
    let mut rejected = store.begin(&c, TransactionMode::ReadWrite).await.unwrap();
    assert!(rejected.claim_edit(&bob).await.is_err());
    assert!(rejected.delete(&c, q).await.is_err());
    assert!(rejected.commit().await.is_err());
    let mut read = store.begin(&c, TransactionMode::ReadOnly).await.unwrap();
    assert_eq!(
        read.edit_receipt(&intent.key).await.unwrap().unwrap().scope,
        intent.scope
    );
    read.rollback().await.unwrap();
}

#[tokio::test]
async fn configured_charset_and_timezone_survive_staging_and_scoped_commit() {
    use crate::{EditableShapefileStore, ShapefileEncoding};
    use futures_util::TryStreamExt;
    use std::collections::BTreeMap;
    use tastegeo_datastore_api::{Query, QueryContext, TransactionMode, Value, VectorStore};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dated.shp");
    let fields = shapefile::dbase::TableWriterBuilder::new()
        .add_character_field("label".try_into().unwrap(), 24)
        .add_date_field("day".try_into().unwrap());
    let mut writer = shapefile::Writer::from_path(&path, fields).unwrap();
    let mut record = shapefile::dbase::Record::default();
    record.insert(
        "label".into(),
        shapefile::dbase::FieldValue::Character(Some("cafe".into())),
    );
    record.insert(
        "day".into(),
        shapefile::dbase::FieldValue::Date(Some(shapefile::dbase::Date::new(2, 1, 2024))),
    );
    writer
        .write_shape_and_record(&shapefile::Point::new(1.0, 2.0), &record)
        .unwrap();
    drop(writer);
    let (_fixture, base) = fixture();
    std::fs::copy(base.with_extension("prj"), path.with_extension("prj")).unwrap();
    let dbf = path.with_extension("dbf");
    let mut bytes = std::fs::read(&dbf).unwrap();
    let header = usize::from(u16::from_le_bytes([bytes[8], bytes[9]]));
    bytes[header + 1..header + 5].copy_from_slice(b"caf\xe9");
    std::fs::write(&dbf, &bytes).unwrap();
    let intent = intent();
    let charset = Some(ShapefileEncoding::Windows1252);
    let timezone = Some("Asia/Seoul");
    EditableShapefileStore::prepare_with_options(
        dir.path(),
        &path,
        &intent.generation,
        charset,
        timezone,
    )
    .unwrap();
    let store = EditableShapefileStore::open_within_with_options(
        dir.path(),
        &path,
        &intent.generation,
        charset,
        timezone,
    )
    .unwrap();
    let mut context = QueryContext::new("configured", 20);
    context.recovery_generation = Some(intent.generation.clone());
    let q = Query {
        type_name: "dated".into(),
        properties: None,
        predicate: None,
        bbox: None,
        sort: vec![],
        offset: 0,
        limit: None,
    };
    let before: Vec<_> = store
        .query(&context, q.clone())
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(before[0].values["label"], Value::String("café".into()));
    let day = before[0].values["day"].clone();
    assert!(matches!(day, Value::DateTime(_)));
    let mut tx = store
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    tx.claim_edit(&intent).await.unwrap();
    tx.update(
        &context,
        q.clone(),
        BTreeMap::from([
            ("label".into(), Value::String("été".into())),
            ("day".into(), day.clone()),
        ]),
    )
    .await
    .unwrap();
    tx.record_edit(&intent, "{}").await.unwrap();
    tx.commit().await.unwrap();
    let after: Vec<_> = store
        .query(&context, q)
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(after[0].values["label"], Value::String("été".into()));
    assert_eq!(after[0].values["day"], day);
    assert_eq!(
        &std::fs::read(dbf).unwrap()[header + 25..header + 33],
        &bytes[header + 25..header + 33]
    );
}

#[tokio::test]
async fn receipt_only_commit_preserves_auxiliary_index_and_data_edit_invalidates_it() {
    use crate::EditableShapefileStore;
    use std::collections::BTreeMap;
    use tastegeo_datastore_api::{Query, QueryContext, TransactionMode, Value, VectorStore};
    let (dir, path) = fixture();
    let index = path.with_extension("qix");
    std::fs::write(&index, b"opaque spatial index").unwrap();
    let intent = intent();
    EditableShapefileStore::prepare(dir.path(), &path, &intent.generation).unwrap();
    let store = EditableShapefileStore::open_within(dir.path(), &path, &intent.generation).unwrap();
    let mut context = QueryContext::new("index", 20);
    context.recovery_generation = Some(intent.generation.clone());
    let mut tx = store
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    tx.claim_edit(&intent).await.unwrap();
    tx.record_edit(&intent, "{}").await.unwrap();
    tx.commit().await.unwrap();
    assert_eq!(std::fs::read(&index).unwrap(), b"opaque spatial index");
    let mut tx = store
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    let q = Query {
        type_name: "rows".into(),
        properties: None,
        predicate: None,
        bbox: None,
        sort: vec![],
        offset: 0,
        limit: None,
    };
    tx.update(
        &context,
        q,
        BTreeMap::from([("label".into(), Value::String("changed".into()))]),
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert!(!index.exists());
}
