use super::*;
use futures_util::TryStreamExt;

fn by_id(id: &str) -> Query {
    Query {
        type_name: "roads".into(),
        properties: Some(
            ["fid", "grade", "small", "medium", "wide", "lanes"]
                .map(str::to_owned)
                .to_vec(),
        ),
        predicate: Some(Predicate::ResourceId(id.into())),
        bbox: None,
        sort: vec![],
        offset: 0,
        limit: Some(1),
    }
}

#[tokio::test]
async fn integer_widths_preserve_bounds_nulls_and_64_bit_identifiers() {
    let (_directory, path) = tests::fixture();
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "ALTER TABLE roads ADD COLUMN small SMALLINT;
         ALTER TABLE roads ADD COLUMN medium MEDIUMINT;
         ALTER TABLE roads ADD COLUMN wide INT;
         UPDATE roads SET grade=127, small=32767, medium=2147483647,
             wide=9223372036854775807, lanes=9007199254740993 WHERE fid=1;
         UPDATE roads SET grade=-128, small=-32768, medium=-2147483648,
             wide=-9223372036854775808 WHERE fid=2;
         UPDATE roads SET fid=9007199254740993 WHERE fid=3;",
        )
        .unwrap();
    drop(connection);
    let store = GeoPackageStore::open(&path).unwrap();
    let context = QueryContext::new("integer-widths", 10);
    let schema = store.schema(&context, "roads").await.unwrap();
    for column in &schema.attributes {
        if ["grade", "small", "medium"].contains(&column.name.as_str()) {
            assert_eq!(column.data_type, DataType::Int32);
        } else if ["fid", "lanes", "wide"].contains(&column.name.as_str()) {
            assert_eq!(column.data_type, DataType::Int64);
        }
    }
    let hints = store.schema_type_hints(&context, "roads").await.unwrap();
    assert_eq!(hints.get("grade"), Some(&SchemaTypeHint::Integer8));
    assert_eq!(hints.get("small"), Some(&SchemaTypeHint::Integer16));
    assert!(!hints.contains_key("medium"));
    let first = store
        .query(&context, by_id("1"))
        .await
        .unwrap()
        .try_collect::<Vec<_>>()
        .await
        .unwrap();
    for (column, expected) in [
        ("grade", Value::Int32(127)),
        ("small", Value::Int32(32767)),
        ("medium", Value::Int32(i32::MAX)),
        ("wide", Value::Int64(i64::MAX)),
        ("lanes", Value::Int64(9_007_199_254_740_993)),
    ] {
        assert_eq!(first[0].values[column], expected);
    }
    let second = store
        .query(&context, by_id("2"))
        .await
        .unwrap()
        .try_collect::<Vec<_>>()
        .await
        .unwrap();
    assert_eq!(second[0].values["grade"], Value::Int32(-128));
    assert_eq!(second[0].values["small"], Value::Int32(-32768));
    assert_eq!(second[0].values["medium"], Value::Int32(i32::MIN));
    assert_eq!(second[0].values["wide"], Value::Int64(i64::MIN));
    let large = store
        .query(&context, by_id("9007199254740993"))
        .await
        .unwrap()
        .try_collect::<Vec<_>>()
        .await
        .unwrap();
    assert_eq!(large[0].id, "9007199254740993");
    assert_eq!(large[0].values["fid"], Value::Int64(9_007_199_254_740_993));
    assert_eq!(large[0].values["grade"], Value::Null);
    let hidden = store.with_primary_keys_exposed(false);
    let mut query = by_id("9007199254740993");
    query.properties = Some(vec!["grade".into()]);
    let rows = hidden
        .query(&context, query)
        .await
        .unwrap()
        .try_collect::<Vec<_>>()
        .await
        .unwrap();
    assert_eq!(rows[0].id, "9007199254740993");
    assert!(!rows[0].values.contains_key("fid"));
    assert!(
        !hidden
            .schema_type_hints(&context, "roads")
            .await
            .unwrap()
            .contains_key("fid")
    );
}
