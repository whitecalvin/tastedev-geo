use super::*;
use futures_util::TryStreamExt;

fn metadata_store() -> MockStore {
    let mut schema = catalog().feature_types[0].schema.clone();
    schema.name = "roads".into();
    for attribute in &mut schema.attributes {
        if attribute.name == "geom" {
            attribute.nullable = true;
        }
    }
    MockStore {
        schema,
        features: (1..=20).map(|index| Feature {
            id: index.to_string(),
            values: BTreeMap::from([
                ("name".into(), Value::String("Main".into())),
                ("geom".into(), Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0))))),
            ]),
        }).collect(),
    }
}

#[tokio::test]
async fn projected_geojson_retains_explicit_null_crs_across_versions() {
    let store = metadata_store();
    let query_context = QueryContext::new("projected-crs", 100);
    for version in ["1.0.0", "1.1.0", "2.0.0"] {
        let raw = format!("SERVICE=WFS&REQUEST=GetFeature&VERSION={version}&TYPENAME=roads&PROPERTYNAME=name&OUTPUTFORMAT=application/json");
        let plan = plan_get_feature(&context(raw.as_bytes()), 100).unwrap();
        let response = execute_get_feature_stream(&store, &query_context, &plan, 64 * 1024).await.unwrap();
        let bytes = response.body.try_collect::<Vec<_>>().await.unwrap().concat();
        let document: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(document.get("crs"), Some(&serde_json::Value::Null), "{version}");
        assert_eq!(document["features"][0]["geometry"], serde_json::Value::Null);
        assert_eq!(document["features"][0]["properties"]["name"], "Main");
        assert_eq!(document["numberMatched"], 20);
    }
}

#[tokio::test]
async fn previous_page_does_not_overlap_current_partial_first_page() {
    let store = metadata_store();
    let query_context = QueryContext::new("previous-page", 100);
    for (offset, previous_start, previous_count) in [(0, None, 0), (1, Some(0), 1), (2, Some(0), 2), (5, Some(0), 5), (7, Some(2), 5)] {
        let raw = format!("SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=roads&COUNT=5&STARTINDEX={offset}&PROPERTYNAME=name&SORTBY=name+A&CQL_FILTER=name%3D%27Main%27&OUTPUTFORMAT=application/json");
        let request = context(raw.as_bytes());
        let mut plan = plan_get_feature(&request, 100).unwrap();
        bind_get_feature_links_with_context(&mut plan, "https://example.invalid/wfs", &request).unwrap();
        let response = execute_get_feature_stream(&store, &query_context, &plan, 64 * 1024).await.unwrap();
        let bytes = response.body.try_collect::<Vec<_>>().await.unwrap().concat();
        let document: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let links = document["links"].as_array().unwrap();
        let relations = links.iter().map(|link| link["rel"].as_str().unwrap()).collect::<Vec<_>>();
        if let Some(start) = previous_start {
            assert_eq!(relations, ["previous", "next"]);
            let href = links[0]["href"].as_str().unwrap();
            let parameters = form_urlencoded::parse(href.split_once('?').unwrap().1.as_bytes()).collect::<BTreeMap<_, _>>();
            assert_eq!(parameters["STARTINDEX"], start.to_string());
            assert_eq!(parameters["COUNT"], previous_count.to_string());
            assert_eq!(parameters["CQL_FILTER"], "name='Main'");
            assert_eq!(parameters["SORTBY"], "name A");
            assert_eq!(parameters["PROPERTYNAME"], "name");
        } else {
            assert_eq!(relations, ["next"]);
            assert!(plan.previous_url.is_none());
        }
        assert_eq!(document["numberReturned"], 5);
    }
}
