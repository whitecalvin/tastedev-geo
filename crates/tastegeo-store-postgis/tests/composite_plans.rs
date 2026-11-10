use std::collections::BTreeMap;

use tastegeo_datastore_api::{
    AttributeDescriptor, AttributeWriteMode, DataType, Feature, FeatureType, Predicate, Query,
    Value,
};
use tastegeo_store_postgis::{Relation, plan_delete, plan_insert, plan_query, plan_update};

fn fixture() -> (Relation, FeatureType, Query) {
    let relation =
        Relation::with_primary_key("public", "assets", &["tenant".into(), "part".into()]).unwrap();
    let schema = FeatureType {
        name: "assets".into(),
        attributes: [
            ("tenant", DataType::String),
            ("part", DataType::Int64),
            ("label", DataType::String),
        ]
        .into_iter()
        .map(|(name, data_type)| AttributeDescriptor {
            name: name.into(),
            data_type,
            nullable: false,
            write_mode: AttributeWriteMode::Required,
        })
        .collect(),
        geometry_attribute: None,
        crs: None,
    };
    let query = Query {
        type_name: "assets".into(),
        properties: None,
        predicate: Some(Predicate::ResourceId("north.7".into())),
        bbox: None,
        sort: vec![],
        offset: 0,
        limit: None,
    };
    (relation, schema, query)
}

#[test]
fn composite_identity_is_preserved_when_keys_are_not_projected() {
    let (relation, schema, mut query) = fixture();
    query.properties = Some(vec!["label".into()]);
    let plan = plan_query(&relation, &schema, &query).unwrap();
    assert_eq!(relation.primary_key_columns(), &["tenant", "part"]);
    assert!(
        plan.sql()
            .contains("\"tenant\"::text || '.' || \"part\"::text")
    );
    assert!(
        plan.sql()
            .contains("(\"tenant\"::text = $1 AND \"part\"::int8 = $2)")
    );
    assert_eq!(plan.parameter_count(), 2);
}

#[test]
fn unicode_and_uri_punctuation_are_literal_bound_key_components() {
    let (relation, schema, mut query) = fixture();
    for component in [
        "서울",
        "north east",
        "a,b",
        "a/b?c#d",
        "a&b\"c",
        "1 OR TRUE",
    ] {
        query.predicate = Some(Predicate::ResourceId(format!("{component}.7")));
        let plan = plan_query(&relation, &schema, &query).unwrap();
        assert_eq!(plan.parameter_count(), 2);
        assert!(!plan.sql().contains(component));
        assert!(plan_delete(&relation, &schema, &query).is_ok());
    }
    for component in ["a+b", "a%20b", "a\tb"] {
        query.predicate = Some(Predicate::ResourceId(format!("{component}.7")));
        assert!(plan_query(&relation, &schema, &query).is_err());
        assert!(plan_delete(&relation, &schema, &query).is_err());
    }
}

#[test]
fn every_key_component_is_immutable_and_used_by_delete() {
    let (relation, schema, query) = fixture();
    for (column, value) in [
        ("tenant", Value::String("south".into())),
        ("part", Value::Int64(9)),
    ] {
        assert!(
            plan_update(
                &relation,
                &schema,
                &query,
                &BTreeMap::from([(column.into(), value)])
            )
            .is_err()
        );
    }
    let plan = plan_delete(&relation, &schema, &query).unwrap();
    assert!(
        plan.sql()
            .contains("\"tenant\"::text = $1 AND \"part\"::int8 = $2")
    );
    assert_eq!(plan.parameter_count(), 2);
}

#[test]
fn malformed_or_ambiguous_ids_never_become_partial_key_predicates() {
    let (relation, schema, mut query) = fixture();
    for id in [
        "north",
        "north.7.extra",
        "north.not-an-integer",
        "north.9223372036854775808",
    ] {
        query.predicate = Some(Predicate::ResourceId(id.into()));
        assert!(plan_query(&relation, &schema, &query).is_err(), "{id}");
        assert!(plan_delete(&relation, &schema, &query).is_err(), "{id}");
    }
    query.predicate = Some(Predicate::ResourceId("x' OR true --.7".into()));
    let literal = plan_delete(&relation, &schema, &query).unwrap();
    assert_eq!(literal.parameter_count(), 2);
    assert!(!literal.sql().contains("OR true"));
}

#[test]
fn insert_returns_the_complete_key_and_refuses_ambiguous_string_components() {
    let (relation, schema, _) = fixture();
    let mut feature = Feature {
        id: "new".into(),
        values: BTreeMap::from([
            ("tenant".into(), Value::String("north".into())),
            ("part".into(), Value::Int64(7)),
            ("label".into(), Value::String("test".into())),
        ]),
    };
    let plan = plan_insert(&relation, &schema, &feature).unwrap();
    assert!(plan.sql().contains("RETURNING CASE WHEN"));
    assert!(
        plan.sql()
            .contains("\"tenant\"::text || '.' || \"part\"::text")
    );
    feature
        .values
        .insert("tenant".into(), Value::String("north.east".into()));
    assert!(plan_insert(&relation, &schema, &feature).is_err());
}

#[test]
fn primary_key_descriptor_rejects_duplicates_and_empty_keys() {
    assert!(Relation::with_primary_key("public", "assets", &[]).is_err());
    assert!(
        Relation::with_primary_key("public", "assets", &["tenant".into(), "tenant".into()])
            .is_err()
    );
}
