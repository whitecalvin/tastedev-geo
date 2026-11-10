use super::*;

fn request(version: &str, first: Option<&str>, second: Option<&str>, barrier: bool) -> String {
    let modern = version == "2.0.0";
    let wfs = if modern {
        "http://www.opengis.net/wfs/2.0"
    } else {
        "http://www.opengis.net/wfs"
    };
    let gml = if modern {
        "http://www.opengis.net/gml/3.2"
    } else {
        "http://www.opengis.net/gml"
    };
    let insert = |handle: Option<&str>, name: &str| {
        let attribute = handle.map_or_else(String::new, |handle| format!(" handle=\"{handle}\""));
        let coordinate = if version == "1.0.0" {
            "<gml:coordinates>127,37</gml:coordinates>"
        } else {
            "<gml:pos>127 37</gml:pos>"
        };
        format!(
            "<wfs:Insert{attribute}><demo:roads><demo:geom><gml:Point srsName=\"EPSG:4326\">{coordinate}</gml:Point></demo:geom><demo:name>{name}</demo:name></demo:roads></wfs:Insert>"
        )
    };
    let barrier = if barrier {
        // A valid non-insert operation terminates the insertion batch.
        if modern {
            "<wfs:Delete typeName=\"demo:roads\"><fes:Filter><fes:ResourceId rid=\"roads.missing\"/></fes:Filter></wfs:Delete>"
        } else {
            "<wfs:Delete typeName=\"demo:roads\"><ogc:Filter><ogc:FeatureId fid=\"roads.missing\"/></ogc:Filter></wfs:Delete>"
        }
    } else {
        ""
    };
    format!(
        "<wfs:Transaction xmlns:wfs=\"{wfs}\" xmlns:gml=\"{gml}\" xmlns:demo=\"urn:demo&amp;roads\" xmlns:ogc=\"http://www.opengis.net/ogc\" xmlns:fes=\"http://www.opengis.net/fes/2.0\" service=\"WFS\" version=\"{version}\" handle=\"whole-request\">{}{barrier}{}</wfs:Transaction>",
        insert(first, "First"),
        insert(second, "Second")
    )
}

#[test]
fn parses_reference_insertion_batch_handles_and_barriers() {
    for version in ["1.0.0", "1.1.0", "2.0.0"] {
        for barrier in [false, true] {
            let xml = request(version, Some("first"), Some("second"), barrier);
            let plan =
                parse_transaction_xml(xml.as_bytes(), &catalog(), TransactionXmlLimits::default())
                    .unwrap();
            assert_eq!(plan.handles.transaction.as_deref(), Some("whole-request"));
            assert_eq!(
                plan.handles.insertions[0],
                InsertHandleBatch {
                    count: if barrier { 1 } else { 2 },
                    handle: Some("first".into())
                }
            );
            if barrier {
                assert_eq!(
                    plan.handles.insertions[1],
                    InsertHandleBatch {
                        count: 1,
                        handle: Some("second".into())
                    }
                );
            } else {
                assert_eq!(plan.handles.insertions.len(), 1);
            }
        }
        // A later label must not replace the first batch element's absent label.
        let xml = request(version, None, Some("second"), false);
        let plan =
            parse_transaction_xml(xml.as_bytes(), &catalog(), TransactionXmlLimits::default())
                .unwrap();
        assert_eq!(plan.handles.insertions, Vec::<InsertHandleBatch>::new());
    }
}

#[test]
fn generation_modes_split_only_the_legacy_profile_that_exposes_them() {
    let xml = request("1.1.0", Some("first"), Some("second"), false).replacen(
        "<wfs:Insert ",
        "<wfs:Insert idgen=\"ReplaceDuplicate\" ",
        1,
    );
    let plan =
        parse_transaction_xml(xml.as_bytes(), &catalog(), TransactionXmlLimits::default()).unwrap();
    assert_eq!(plan.handles.insertions.len(), 2);
    let default = xml.replace("ReplaceDuplicate", "GenerateNew");
    let plan = parse_transaction_xml(
        default.as_bytes(),
        &catalog(),
        TransactionXmlLimits::default(),
    )
    .unwrap();
    assert_eq!(plan.handles.insertions.len(), 1);
}

fn handle_values(xml: &[u8]) -> Vec<String> {
    let mut reader = Reader::from_reader(xml);
    let mut found = Vec::new();
    loop {
        match reader.read_event().unwrap() {
            Event::Start(start) | Event::Empty(start) => {
                for attribute in start.attributes() {
                    let attribute = attribute.unwrap();
                    if attribute.key.as_ref() == b"handle" {
                        found.push(
                            attribute
                                .decoded_and_normalized_value(
                                    quick_xml::XmlVersion::Implicit1_0,
                                    reader.decoder(),
                                )
                                .unwrap()
                                .into_owned(),
                        );
                    }
                }
            }
            Event::Eof => return found,
            _ => {}
        }
    }
}

#[test]
fn encodes_handle_attributes_as_valid_xml_without_losing_whitespace() {
    let value = "quote\" apostrophe' & <tag>\r\n\t서울";
    let summary = TransactionSummary {
        inserted: 2,
        inserted_ids: vec!["roads.1".into(), "roads.2".into()],
        handles: TransactionHandles {
            transaction: Some(value.into()),
            insertions: vec![InsertHandleBatch {
                count: 2,
                handle: Some(value.into()),
            }],
        },
        ..TransactionSummary::default()
    };
    for version in [V100, V110, V200] {
        let response = transaction_response_for_version(&summary, version, 4096).unwrap();
        assert_eq!(
            handle_values(&response.body),
            vec![value; if version == V100 { 3 } else { 2 }]
        );
    }
    let mut invalid = summary;
    invalid.handles.transaction = Some("invalid\0attribute".into());
    assert_eq!(
        transaction_response_for_version(&invalid, V200, 4096),
        Err(WfsError::InvalidQuery)
    );
}

#[test]
fn legacy_empty_insert_results_use_the_reference_placeholder_without_changing_counts() {
    for version in [V100, V110] {
        let summary = TransactionSummary {
            updated: 1,
            ..TransactionSummary::default()
        };
        let response = transaction_response_for_version(&summary, version, 4096).unwrap();
        let xml = String::from_utf8(response.body).unwrap();
        assert!(xml.contains("<ogc:FeatureId fid=\"none\"/>"));
        assert_eq!(summary.inserted, 0);
        assert_eq!(summary.inserted_ids, Vec::<String>::new());
    }
}

#[test]
fn preserves_old_receipt_json_and_round_trips_new_correlation() {
    let old = r#"{"inserted":0,"updated":0,"replaced":0,"deleted":0,"inserted_ids":[],"inserted_versions":[],"updated_versions":[],"replaced_versions":[],"lock_release_deferred":false,"mutation_permit_release_deferred":false}"#;
    let summary: TransactionSummary = serde_json::from_str(old).unwrap();
    assert!(summary.handles.is_empty());
    assert_eq!(serde_json::to_string(&summary).unwrap(), old);
    let mut new = summary;
    new.inserted = 1;
    new.inserted_ids.push("roads.1".into());
    new.handles = TransactionHandles {
        transaction: Some("whole".into()),
        insertions: vec![InsertHandleBatch {
            count: 1,
            handle: Some("original".into()),
        }],
    };
    assert_eq!(
        serde_json::from_str::<TransactionSummary>(&serde_json::to_string(&new).unwrap()).unwrap(),
        new
    );
    assert!(transaction_response_for_version(&new, V200, 16).is_err());
    new.handles.insertions[0].count = 2;
    assert_eq!(
        transaction_response_for_version(&new, V200, 4096),
        Err(WfsError::InvalidQuery)
    );
}

#[tokio::test]
async fn rolls_back_when_the_actual_reply_cannot_fit_before_committing() {
    let xml = request("2.0.0", Some("first"), Some("second"), false);
    let plan = parse_transaction_xml(xml.as_bytes(), &catalog(), TransactionXmlLimits::default())
        .unwrap()
        .with_response_limit(64);
    assert!(crate::transaction_handles::validate_plan_budget(&plan).is_ok());
    let mut schema = catalog().feature_types.remove(0).schema;
    schema.name = "demo:roads".into();
    let committed = Arc::new(Mutex::new(Vec::new()));
    let store = atomic_store(schema, Arc::clone(&committed), false, true);
    assert_eq!(
        execute_transaction(&store, &QueryContext::new("bounded-handles", 10), &plan).await,
        Err(WfsError::OutputLimit)
    );
    assert!(committed.lock().unwrap().is_empty());
    let summary = execute_transaction(
        &store,
        &QueryContext::new("bounded-handles-retry", 10),
        &plan.with_response_limit(4096),
    )
    .await
    .unwrap();
    assert_eq!(summary.inserted, 2);
    assert_eq!(
        summary.handles.insertions[0].handle.as_deref(),
        Some("first")
    );
    assert_eq!(committed.lock().unwrap().len(), 2);
}

#[test]
fn handle_values_keep_the_existing_request_bound_instead_of_tightening_old_receipts() {
    let handle = "x".repeat(65_537);
    let xml =
        request("2.0.0", Some("first"), Some("second"), false).replace("whole-request", &handle);
    let plan = parse_transaction_xml(
        xml.as_bytes(),
        &catalog(),
        TransactionXmlLimits {
            max_value_bytes: 16,
            ..TransactionXmlLimits::default()
        },
    )
    .unwrap();
    assert_eq!(plan.handles.transaction.as_deref(), Some(handle.as_str()));
}
