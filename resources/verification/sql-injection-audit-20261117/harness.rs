use std::{collections::BTreeMap, fs, path::PathBuf};
use tastegeo_datastore_api::{AttributeDescriptor, AttributeWriteMode, Comparison, DataType, FeatureType, Literal, Predicate, Query};
use tastegeo_store_postgis::{Relation, SqlView, SqlViewParameter, plan_query, plan_query_with_view_parameters};

fn main() {
    let output = PathBuf::from(std::env::var("SQLI_AUDIT_OUT").expect("owned output"));
    let schema = FeatureType {
        name: "audit_layer".into(),
        attributes: vec![AttributeDescriptor { name: "id".into(), data_type: DataType::Int64, nullable: false, write_mode: AttributeWriteMode::Required }],
        geometry_attribute: None, crs: None,
    };
    let query = Query { type_name: schema.name.clone(), properties: None, predicate: None, bbox: None, sort: Vec::new(), offset: 0, limit: None };
    let mut view = SqlView {
        name: schema.name.clone(), sql: "SELECT id FROM audit_rows WHERE id = %id%".into(), escape_sql: false,
        key_column: Some("id".into()), geometry: None,
        parameters: vec![SqlViewParameter { name: "id".into(), default_value: Some("1".into()), validator: None }],
    };
    view.validate().unwrap();
    for escaped in [false, true] {
        view.escape_sql = escaped;
        let relation = Relation::sql_view("public", view.clone()).unwrap();
        for (name, value) in [("normal", "1"), ("boolean", "1 OR TRUE"), ("union", "0 UNION ALL SELECT id FROM audit_hidden")] {
            let given = BTreeMap::from([("id".into(), value.into())]);
            match plan_query_with_view_parameters(&relation, &schema, &query, &given) {
                Ok(plan) if name == "normal" => {
                    fs::write(output.join(format!("fixed-view-{name}-{escaped}.sql")), format!("{};\n", plan.sql())).unwrap();
                }
                Err(_) if name != "normal" => {}
                _ => panic!("unexpected SQL view result for {name}"),
            }
        }
    }
    view.parameters[0].validator = Some("^[0-9]+$".into());
    assert!(view.substitute(&BTreeMap::from([("id".into(), "1 OR TRUE".into())])).is_err());
    view.parameters[0].validator = Some(".*".into());
    assert!(view.substitute(&BTreeMap::from([("id".into(), "1; SELECT 2".into())])).is_err());
    let relation = Relation::new("public", "audit_rows", "id").unwrap();
    let mut filter_query = query.clone();
    filter_query.predicate = Some(Predicate::Compare { property: "id".into(), operator: Comparison::Equal, literal: Literal::Int64(1) });
    let plan = plan_query(&relation, &schema, &filter_query).unwrap();
    assert_eq!(plan.parameter_count(), 1);
    assert!(plan.sql().contains("$1"));
    for function in ["jsonArrayContains", "strStartsWith", "strEndsWith"] {
        let input = format!("{function}(name, 'x', 'y') = true");
        assert!(tastegeo_filter::parse_cql(&input, tastegeo_filter::FilterLimits::default()).is_err(), "{function}");
    }
    fs::write(output.join("fixed-harness-results.json"), "{\"defaultValidatorRejectedBooleanSql\":true,\"defaultValidatorRejectedUnionSql\":true,\"escapeSqlUnquotedExpressionRejected\":true,\"strictNumericValidatorRejected\":true,\"multiStatementRejected\":true,\"ordinaryFilterBound\":true,\"knownVulnerableFunctionsRejected\":3}\n").unwrap();
    println!("SQL view expressions rejected and normal numeric query preserved");
}
