#[test]
fn unicode_identifiers_are_quoted_and_composite_values_stay_bound() {
    let relation =
        Relation::with_primary_key("공간", "지도", &["순번".to_owned(), "구역".to_owned()])
            .unwrap();
    assert_eq!(relation.qualified(), "\"공간\".\"지도\"");
    assert_eq!(relation.primary_key_columns(), ["순번", "구역"]);
    let schema = FeatureType {
        name: "지도".into(),
        attributes: vec![
            AttributeDescriptor {
                name: "순번".into(),
                data_type: DataType::Int64,
                nullable: false,
                write_mode: AttributeWriteMode::Required,
            },
            AttributeDescriptor {
                name: "구역".into(),
                data_type: DataType::String,
                nullable: false,
                write_mode: AttributeWriteMode::Required,
            },
        ],
        geometry_attribute: None,
        crs: None,
    };
    let query = Query {
        type_name: "지도".into(),
        properties: None,
        predicate: Some(Predicate::ResourceId("7.서울' OR true --".into())),
        bbox: None,
        sort: Vec::new(),
        offset: 0,
        limit: None,
    };
    let plan = plan_query(&relation, &schema, &query).unwrap();
    assert!(plan.sql.contains("\"공간\".\"지도\""));
    assert!(plan.sql.contains("\"순번\"::int8 = $1"));
    assert!(plan.sql.contains("\"구역\"::text = $2"));
    assert!(!plan.sql.contains("서울"));
    assert!(matches!(plan.parameters.as_slice(),
        [SqlParameter::Int64(7), SqlParameter::String(value)] if value == "서울' OR true --"));
}

#[test]
fn unicode_identifier_limits_are_bytes_and_sql_delimiters_stay_rejected() {
    for name in ["공간", "Δείγμα_2", "Café", &"가".repeat(21)] {
        assert!(Relation::new(name, name, name).is_ok(), "{name}");
    }
    for name in [
        "",
        "1구역",
        "구역 이름",
        "구역\"",
        "구역;DROP",
        "구역\0",
        "구역\n",
        "🔑",
        &"가".repeat(22),
    ] {
        assert!(
            matches!(
                Relation::new(name, "지도", "순번"),
                Err(StoreError::InvalidSchema)
            ),
            "{name:?}"
        );
    }
}
