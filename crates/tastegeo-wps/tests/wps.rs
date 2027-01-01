//! WPS 1.0.0 requests over KVP and XML against the `JTS:` processes.

use tastegeo_wps::{WpsLimits, WpsRequest, WpsResponse, handle, parse_kvp, parse_xml};

const ONLINE: &str = "https://example.invalid/wps";

fn kvp(query: &str) -> WpsResponse {
    match parse_kvp(query.as_bytes()) {
        Ok(request) => handle(&request, ONLINE, &WpsLimits::default()),
        Err(exception) => exception.response(),
    }
}

fn xml(body: &str) -> WpsResponse {
    match parse_xml(body.as_bytes(), &WpsLimits::default()) {
        Ok(request) => handle(&request, ONLINE, &WpsLimits::default()),
        Err(exception) => exception.response(),
    }
}

fn text(response: &WpsResponse) -> String {
    String::from_utf8(response.body.clone()).unwrap()
}

fn number(response: &WpsResponse) -> f64 {
    assert_eq!(response.status, 200, "{}", text(response));
    text(response).parse().unwrap()
}

/// Shoelace area of the rings of a WKT polygon or multipolygon (outer minus holes).
fn wkt_area(wkt: &str) -> f64 {
    fn ring(points: &[tastegeo_geometry::Coordinate]) -> f64 {
        points
            .windows(2)
            .map(|pair| pair[0].x * pair[1].y - pair[1].x * pair[0].y)
            .sum::<f64>()
            .abs()
            / 2.0
    }
    fn polygon(rings: &[Vec<tastegeo_geometry::Coordinate>]) -> f64 {
        rings.first().map_or(0.0, |outer| ring(outer))
            - rings.iter().skip(1).map(|hole| ring(hole)).sum::<f64>()
    }
    let geometry = tastegeo_geometry::from_wkt(wkt, tastegeo_geometry::GeometryLimits::default())
        .unwrap()
        .geometry;
    match geometry {
        tastegeo_geometry::Geometry::Polygon(rings) => polygon(&rings),
        tastegeo_geometry::Geometry::MultiPolygon(polygons) => {
            polygons.iter().map(|rings| polygon(rings)).sum()
        }
        other => panic!("not polygonal: {other:?}"),
    }
}

#[test]
fn capabilities_and_descriptions_list_the_jts_processes() {
    let response = kvp("service=WPS&version=1.0.0&request=GetCapabilities");
    assert_eq!(response.status, 200);
    let body = text(&response);
    assert!(body.contains("<ows:Identifier>JTS:buffer</ows:Identifier>"));
    assert!(body.contains("<ows:Identifier>JTS:union</ows:Identifier>"));
    assert!(body.contains("xlink:href=\"https://example.invalid/wps?\""));
    assert_eq!(
        parse_xml(b"<wps:GetCapabilities xmlns:wps=\"http://www.opengis.net/wps/1.0.0\" service=\"WPS\"/>", &WpsLimits::default()),
        Ok(WpsRequest::GetCapabilities)
    );

    let body = text(&kvp(
        "service=WPS&version=1.0.0&request=DescribeProcess&identifier=JTS:buffer",
    ));
    assert!(body.contains("<ows:Identifier>distance</ows:Identifier>"));
    assert!(body.contains("ows:reference=\"xs:double\""));
    assert!(body.contains("<MimeType>application/json</MimeType>"));
    assert!(body.contains(
        "<Input maxOccurs=\"1\" minOccurs=\"0\"><ows:Identifier>capStyle</ows:Identifier>"
    ));
    let all = text(&kvp(
        "service=WPS&version=1.0.0&request=DescribeProcess&identifier=ALL",
    ));
    assert_eq!(
        all.matches("<ProcessDescription ").count(),
        tastegeo_wps::process_identifiers().len()
    );
    assert!(all.contains(
        "<Input maxOccurs=\"unbounded\" minOccurs=\"2\"><ows:Identifier>geom</ows:Identifier>"
    ));

    let unknown = kvp("service=WPS&version=1.0.0&request=DescribeProcess&identifier=gs:Nope");
    assert_eq!(unknown.status, 400);
    assert!(text(&unknown).contains("exceptionCode=\"InvalidParameterValue\""));
    assert!(text(&kvp("service=WPS&request=Transmogrify")).contains("OperationNotSupported"));
    assert!(
        text(&kvp("service=WPS&version=2.0.0&request=GetCapabilities"))
            .contains("locator=\"version\"")
    );
}

#[test]
fn kvp_execute_measures_and_buffers() {
    let area = number(&kvp(
        "service=WPS&version=1.0.0&request=Execute&identifier=JTS:area&DataInputs=geom=POLYGON((0 0,4 0,4 3,0 3,0 0))@mimeType=application/wkt&RawDataOutput=result",
    ));
    assert!((area - 12.0).abs() < 1e-9);
    let length = number(&kvp(
        "service=WPS&request=Execute&identifier=JTS:length&DataInputs=geom=LINESTRING(0 0,3 4,3 10)&RawDataOutput=result",
    ));
    assert!((length - 11.0).abs() < 1e-9);
    let distance = number(&kvp(
        "service=WPS&request=Execute&identifier=JTS:distance&DataInputs=a=POINT(0 0);b=POINT(3 4)&RawDataOutput=result",
    ));
    assert!((distance - 5.0).abs() < 1e-9);

    // A unit-radius buffer of a point is close to a circle: area near pi.
    let response = kvp(
        "service=WPS&request=Execute&identifier=JTS:buffer&DataInputs=geom=POINT(0 0)@mimeType=application/wkt;distance=1;quadrantSegments=16&RawDataOutput=result@mimeType=application/wkt",
    );
    assert_eq!(response.status, 200, "{}", text(&response));
    assert_eq!(response.content_type, "application/wkt");
    let buffered = wkt_area(&text(&response));
    assert!((buffered - std::f64::consts::PI).abs() < 0.02, "{buffered}");

    let centroid = kvp(
        "service=WPS&request=Execute&identifier=JTS:centroid&DataInputs=geom=POLYGON((0 0,2 0,2 2,0 2,0 0))&RawDataOutput=result@mimeType=application/json",
    );
    assert_eq!(centroid.content_type, "application/json");
    assert!(
        text(&centroid).contains("\"coordinates\":[1.0,1.0]")
            || text(&centroid).contains("\"coordinates\":[1,1]"),
        "{}",
        text(&centroid)
    );

    let missing = kvp(
        "service=WPS&request=Execute&identifier=JTS:buffer&DataInputs=geom=POINT(0 0)&RawDataOutput=result",
    );
    assert!(
        text(&missing).contains("exceptionCode=\"MissingParameterValue\" locator=\"distance\"")
    );
    let unknown = kvp(
        "service=WPS&request=Execute&identifier=JTS:area&DataInputs=geom=POINT(0 0);colour=red",
    );
    assert!(text(&unknown).contains("locator=\"colour\""));
    let reference = kvp(
        "service=WPS&request=Execute&identifier=JTS:area&DataInputs=geom=@href=http://169.254.169.254/",
    );
    assert!(text(&reference).contains("references to other servers"));
    let bad = kvp(
        "service=WPS&request=Execute&identifier=JTS:area&DataInputs=geom=POLYGON((0 0,1 0&RawDataOutput=result",
    );
    assert!(text(&bad).contains("not a valid geometry"));
}

#[test]
fn xml_execute_overlays_polygons_and_answers_in_documents() {
    let execute = |identifier: &str, inputs: &str, form: &str| {
        xml(&format!(
            r#"<?xml version="1.0"?><wps:Execute version="1.0.0" service="WPS" xmlns:wps="http://www.opengis.net/wps/1.0.0" xmlns:ows="http://www.opengis.net/ows/1.1"><ows:Identifier>{identifier}</ows:Identifier><wps:DataInputs>{inputs}</wps:DataInputs><wps:ResponseForm>{form}</wps:ResponseForm></wps:Execute>"#
        ))
    };
    let complex = |name: &str, mime: &str, value: &str| {
        format!(
            r#"<wps:Input><ows:Identifier>{name}</ows:Identifier><wps:Data><wps:ComplexData mimeType="{mime}"><![CDATA[{value}]]></wps:ComplexData></wps:Data></wps:Input>"#
        )
    };
    let raw = r#"<wps:RawDataOutput mimeType="application/wkt"><ows:Identifier>result</ows:Identifier></wps:RawDataOutput>"#;
    let squares = complex("a", "application/wkt", "POLYGON((0 0,2 0,2 2,0 2,0 0))")
        + &complex(
            "b",
            "application/json",
            r#"{"type":"Polygon","coordinates":[[[1,1],[3,1],[3,3],[1,3],[1,1]]]}"#,
        );
    let intersection = execute("JTS:intersection", &squares, raw);
    assert_eq!(intersection.status, 200, "{}", text(&intersection));
    assert!((wkt_area(&text(&intersection)) - 1.0).abs() < 1e-9);
    assert!((wkt_area(&text(&execute("JTS:difference", &squares, raw))) - 3.0).abs() < 1e-9);
    assert!((wkt_area(&text(&execute("JTS:symDifference", &squares, raw))) - 6.0).abs() < 1e-9);
    let union = complex("geom", "application/wkt", "POLYGON((0 0,2 0,2 2,0 2,0 0))")
        + &complex("geom", "application/wkt", "POLYGON((1 1,3 1,3 3,1 3,1 1))")
        + &complex(
            "geom",
            "application/wkt",
            "POLYGON((10 10,11 10,11 11,10 11,10 10))",
        );
    assert!((wkt_area(&text(&execute("JTS:union", &union, raw))) - 8.0).abs() < 1e-9);

    let document = execute(
        "JTS:intersects",
        &squares,
        r"<wps:ResponseDocument><wps:Output><ows:Identifier>result</ows:Identifier></wps:Output></wps:ResponseDocument>",
    );
    let body = text(&document);
    assert!(body.contains("<wps:ProcessSucceeded>"), "{body}");
    assert!(body.contains("<wps:LiteralData dataType=\"xs:boolean\">true</wps:LiteralData>"));
    let literal = format!(
        "{}{}",
        complex("geom", "application/wkt", "POINT(0 0)"),
        r"<wps:Input><ows:Identifier>distance</ows:Identifier><wps:Data><wps:LiteralData>2</wps:LiteralData></wps:Data></wps:Input>"
    );
    let buffered = execute("JTS:buffer", &literal, "");
    assert!(
        text(&buffered).contains("<wps:ComplexData mimeType=\"application/wkt\">MULTIPOLYGON"),
        "{}",
        text(&buffered)
    );

    let lines = complex("a", "application/wkt", "LINESTRING(0 0,1 1)")
        + &complex("b", "application/wkt", "POINT(5 5)");
    assert!(text(&execute("JTS:intersection", &lines, raw)).contains("polygon or multipolygon"));
    let bowtie = complex("geom", "application/wkt", "POLYGON((0 0,2 2,2 0,0 2,0 0))");
    assert_eq!(text(&execute("JTS:isValid", &bowtie, raw)), "false");

    let gml = r#"<wps:Input><ows:Identifier>geom</ows:Identifier><wps:Data><wps:ComplexData mimeType="text/xml; subtype=gml/3.1.1"><gml:Point xmlns:gml="http://www.opengis.net/gml"><gml:pos>0 0</gml:pos></gml:Point></wps:ComplexData></wps:Data></wps:Input>"#;
    assert_eq!(text(&execute("JTS:area", gml, raw)), "0");
    let gml_square = r#"<wps:Input><ows:Identifier>geom</ows:Identifier><wps:Data><wps:ComplexData mimeType="text/xml; subtype=gml/3.1.1"><gml:Polygon xmlns:gml="http://www.opengis.net/gml"><gml:exterior><gml:LinearRing><gml:posList>0 0 2 0 2 2 0 2 0 0</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon></wps:ComplexData></wps:Data></wps:Input>"#;
    assert_eq!(text(&execute("JTS:area", gml_square, raw)), "4");
    let reference = r#"<wps:Input><ows:Identifier>geom</ows:Identifier><wps:Reference xlink:href="http://169.254.169.254/" xmlns:xlink="http://www.w3.org/1999/xlink"/></wps:Input>"#;
    assert!(text(&execute("JTS:area", reference, raw)).contains("references to other servers"));
    assert!(text(&xml("<!DOCTYPE x [<!ENTITY a \"b\">]><wps:Execute/>")).contains("document type"));
}

#[test]
fn vec_processes_read_referenced_layers() {
    use tastegeo_geometry::{Coordinate, Geometry};
    use tastegeo_wps::{FeatureInputs, handle_with_features, layer_references};

    let point = |x: f64, y: f64| Geometry::Point(Some(Coordinate { x, y, z: None }));
    let body = |identifier: &str, reference: &str| {
        format!(
            r#"<wps:Execute service="WPS" version="1.0.0" xmlns:wps="http://www.opengis.net/wps/1.0.0" xmlns:ows="http://www.opengis.net/ows/1.1" xmlns:xlink="http://www.w3.org/1999/xlink"><ows:Identifier>{identifier}</ows:Identifier><wps:DataInputs><wps:Input><ows:Identifier>features</ows:Identifier>{reference}</wps:Input></wps:DataInputs><wps:RawDataOutput><ows:Identifier>result</ows:Identifier></wps:RawDataOutput></wps:Execute>"#
        )
    };
    let get = r#"<wps:Reference mimeType="text/xml" xlink:href="http://geoserver/wfs?service=WFS&amp;request=GetFeature&amp;typeName=topp:states&amp;CQL_FILTER=PERSONS%3E1"/>"#;
    let post = r#"<wps:Reference mimeType="text/xml" xlink:href="http://geoserver/wfs" method="POST"><wps:Body><wfs:GetFeature service="WFS" version="1.0.0" xmlns:wfs="http://www.opengis.net/wfs"><wfs:Query typeName="tiger:poi"/></wfs:GetFeature></wps:Body></wps:Reference>"#;

    let run = |identifier: &str, reference: &str, features: &[Geometry]| {
        let request = parse_xml(
            body(identifier, reference).as_bytes(),
            &WpsLimits::default(),
        )
        .unwrap();
        let references = layer_references(&request).unwrap();
        assert_eq!(references.len(), 1);
        let mut inputs = FeatureInputs::default();
        inputs.insert(&references[0], features.to_vec());
        (
            references[0].clone(),
            handle_with_features(&request, ONLINE, &WpsLimits::default(), &inputs),
        )
    };

    let (reference, count) = run("vec:Count", get, &[point(0.0, 0.0), point(4.0, 2.0)]);
    assert_eq!(reference.type_name, "topp:states");
    assert_eq!(reference.cql_filter.as_deref(), Some("PERSONS>1"));
    assert_eq!(text(&count), "2");

    let (reference, bounds) = run("vec:Bounds", post, &[point(0.0, 0.0), point(4.0, 2.0)]);
    assert_eq!(reference.type_name, "tiger:poi");
    assert_eq!(reference.cql_filter, None);
    assert!(
        (wkt_area(&text(&bounds)) - 8.0).abs() < 1e-9,
        "{}",
        text(&bounds)
    );

    let (_, collected) = run("vec:CollectGeometries", get, &[point(1.0, 2.0)]);
    assert!(
        text(&collected).starts_with("GEOMETRYCOLLECTION"),
        "{}",
        text(&collected)
    );

    // Without the features read by the caller the process answers with an exception.
    let request = parse_xml(body("vec:Count", get).as_bytes(), &WpsLimits::default()).unwrap();
    assert!(text(&handle(&request, ONLINE, &WpsLimits::default())).contains("were not read"));

    let outside = r#"<wps:Reference xlink:href="http://geoserver.example.com/wfs?typeName=a:b"/>"#;
    let request = parse_xml(body("vec:Count", outside).as_bytes(), &WpsLimits::default()).unwrap();
    assert!(
        layer_references(&request)
            .unwrap_err()
            .message
            .contains("references to other servers")
    );
    let two = r#"<wps:Reference xlink:href="http://geoserver/wfs?typeName=a:b,c:d"/>"#;
    let request = parse_xml(body("vec:Count", two).as_bytes(), &WpsLimits::default()).unwrap();
    assert!(layer_references(&request).is_err());

    let describe = kvp("service=WPS&request=DescribeProcess&identifier=vec:Count");
    assert!(
        text(&describe).contains("subtype=wfs-collection/1.0"),
        "{}",
        text(&describe)
    );
}

#[test]
fn vec_query_clip_and_buffer_return_feature_collections() {
    use tastegeo_wps::{FeatureInputs, handle_with_features, layer_references};

    let layer = br#"{"type":"FeatureCollection","features":[
{"type":"Feature","id":"s.1","geometry":{"type":"Polygon","coordinates":[[[0,0],[4,0],[4,4],[0,4],[0,0]]]},"properties":{"name":"big","persons":100}},
{"type":"Feature","id":"s.2","geometry":{"type":"Point","coordinates":[10,10]},"properties":{"name":"far","persons":5}},
{"type":"Feature","id":"s.3","geometry":{"type":"LineString","coordinates":[[-1,1],[5,1]]},"properties":{"name":"road","persons":50}}]}"#;
    let run = |identifier: &str, extra: &str, output: &str| {
        let body = format!(
            r#"<wps:Execute service="WPS" version="1.0.0" xmlns:wps="http://www.opengis.net/wps/1.0.0" xmlns:ows="http://www.opengis.net/ows/1.1" xmlns:xlink="http://www.w3.org/1999/xlink"><ows:Identifier>{identifier}</ows:Identifier><wps:DataInputs><wps:Input><ows:Identifier>features</ows:Identifier><wps:Reference xlink:href="http://geoserver/wfs?typeName=topp:states"/></wps:Input>{extra}</wps:DataInputs><wps:ResponseForm><wps:RawDataOutput{output}><ows:Identifier>result</ows:Identifier></wps:RawDataOutput></wps:ResponseForm></wps:Execute>"#
        );
        let request = parse_xml(body.as_bytes(), &WpsLimits::default()).unwrap();
        let references = layer_references(&request).unwrap();
        let mut inputs = FeatureInputs::default();
        inputs
            .insert_geojson(
                &references[0],
                layer,
                tastegeo_geometry::GeometryLimits::default(),
            )
            .unwrap();
        handle_with_features(&request, ONLINE, &WpsLimits::default(), &inputs)
    };
    let literal = |name: &str, value: &str| {
        format!(
            r"<wps:Input><ows:Identifier>{name}</ows:Identifier><wps:Data><wps:LiteralData>{value}</wps:LiteralData></wps:Data></wps:Input>"
        )
    };
    let collection = |response: &WpsResponse| -> serde_json::Value {
        assert_eq!(response.status, 200, "{}", text(response));
        assert_eq!(response.content_type, "application/json");
        serde_json::from_slice(&response.body).unwrap()
    };

    let queried = collection(&run(
        "vec:Query",
        &(literal("filter", "persons &gt; 10") + &literal("attribute", "name")),
        "",
    ));
    let features = queried["features"].as_array().unwrap();
    assert_eq!(features.len(), 2);
    assert_eq!(
        features[0]["properties"],
        serde_json::json!({ "name": "big" })
    );
    assert_eq!(features[1]["id"], "s.3");
    assert!(
        text(&run("vec:Query", &literal("attribute", "nope"), "")).contains("no attribute nope")
    );
    assert!(
        text(&run("vec:Query", &literal("filter", "persons &gt;"), ""))
            .contains("locator=\"filter\"")
    );
    assert!(
        text(&run("vec:Query", "", r#" mimeType="text/xml""#))
            .contains("feature collections are given as application/json")
    );

    let clip = r#"<wps:Input><ows:Identifier>clip</ows:Identifier><wps:Data><wps:ComplexData mimeType="application/wkt">POLYGON((2 -1,6 -1,6 6,2 6,2 -1))</wps:ComplexData></wps:Data></wps:Input>"#;
    let clipped = collection(&run("vec:Clip", clip, ""));
    let features = clipped["features"].as_array().unwrap();
    assert_eq!(features.len(), 2, "the far point is dropped");
    assert_eq!(features[0]["geometry"]["type"], "MultiPolygon");
    assert_eq!(
        features[0]["geometry"]["coordinates"][0][0]
            .as_array()
            .unwrap()
            .len(),
        5
    );
    assert_eq!(
        features[1]["geometry"]["coordinates"],
        serde_json::json!([[[2.0, 1.0], [5.0, 1.0]]])
    );

    let buffered = collection(&run(
        "vec:BufferFeatureCollection",
        &literal("distance", "1"),
        "",
    ));
    assert_eq!(buffered["features"].as_array().unwrap().len(), 3);
    assert!(
        buffered["features"]
            .as_array()
            .unwrap()
            .iter()
            .all(|one| one["geometry"]["type"] == "MultiPolygon")
    );
    assert_eq!(buffered["features"][1]["properties"]["persons"], 5);

    let describe = kvp("service=WPS&request=DescribeProcess&identifier=vec:Query");
    assert!(
        text(&describe).contains("<ComplexOutput><Default><Format><MimeType>application/json"),
        "{}",
        text(&describe)
    );
}

#[test]
fn stored_executions_are_read_from_xml_and_kvp_and_get_status_documents() {
    let body = r#"<?xml version="1.0"?><wps:Execute version="1.0.0" service="WPS" xmlns:wps="http://www.opengis.net/wps/1.0.0" xmlns:ows="http://www.opengis.net/ows/1.1"><ows:Identifier>JTS:area</ows:Identifier><wps:DataInputs><wps:Input><ows:Identifier>geom</ows:Identifier><wps:Data><wps:ComplexData mimeType="application/wkt">POLYGON((0 0,2 0,2 2,0 2,0 0))</wps:ComplexData></wps:Data></wps:Input></wps:DataInputs><wps:ResponseForm><wps:ResponseDocument storeExecuteResponse="true" status="true"><wps:Output><ows:Identifier>result</ows:Identifier></wps:Output></wps:ResponseDocument></wps:ResponseForm></wps:Execute>"#;
    let WpsRequest::Execute(execute) = parse_xml(body.as_bytes(), &WpsLimits::default()).unwrap()
    else {
        panic!("an Execute request");
    };
    assert!(execute.store && execute.status);
    assert!(tastegeo_wps::check_stored(&execute).is_ok());

    let WpsRequest::Execute(raw) = parse_kvp(
        b"service=WPS&request=Execute&identifier=JTS:area&RawDataOutput=result&storeExecuteResponse=true",
    )
    .unwrap() else {
        panic!("an Execute request");
    };
    assert!(raw.store && !raw.status);
    assert!(
        tastegeo_wps::check_stored(&raw).is_err(),
        "a raw result cannot be stored"
    );
    assert_eq!(
        parse_kvp(b"service=WPS&request=GetExecutionStatus&executionId=abc-12").unwrap(),
        WpsRequest::GetExecutionStatus("abc-12".into())
    );
    assert_eq!(
        parse_kvp(b"service=WPS&request=Dismiss&executionId=abc-12").unwrap(),
        WpsRequest::Dismiss("abc-12".into())
    );
    assert!(parse_kvp(b"service=WPS&request=GetExecutionStatus&executionId=../x").is_err());

    let location =
        "https://example.invalid/wps?service=WPS&request=GetExecutionStatus&executionId=abc-12";
    let started = text(&tastegeo_wps::execution_status(
        "JTS:area",
        ONLINE,
        location,
        tastegeo_wps::ExecutionPhase::Started { percent: 40 },
    ));
    assert!(started.contains("statusLocation=\"https://example.invalid/wps?service=WPS&amp;request=GetExecutionStatus&amp;executionId=abc-12\""), "{started}");
    assert!(
        started.contains("<wps:ProcessStarted percentCompleted=\"40\">"),
        "{started}"
    );
    let failed = text(&tastegeo_wps::execution_failed(
        "JTS:area",
        ONLINE,
        location,
        &tastegeo_wps::WpsException {
            code: "NoApplicableCode",
            locator: None,
            message: "gone".into(),
        },
    ));
    assert!(
        failed.contains("<wps:ProcessFailed><ows:ExceptionReport"),
        "{failed}"
    );
    let done = xml(&body.replace(" storeExecuteResponse=\"true\" status=\"true\"", ""));
    let done = String::from_utf8(tastegeo_wps::with_status_location(&done.body, location)).unwrap();
    assert!(
        done.contains("<wps:ExecuteResponse statusLocation=")
            && done.contains("<wps:ProcessSucceeded>"),
        "{done}"
    );
    assert!(
        text(&kvp(
            "service=WPS&request=DescribeProcess&identifier=JTS:area"
        ))
        .contains("statusSupported=\"true\" storeSupported=\"true\"")
    );
}

#[test]
fn capabilities_negotiate_the_version() {
    for (list, accepted) in [
        ("1.0.0", true),
        ("", true),
        ("2.0.0,1.0.0", true),
        ("3.0.0", false),
    ] {
        let kvp = parse_kvp(
            format!("service=WPS&request=GetCapabilities&AcceptVersions={list}").as_bytes(),
        );
        let versions = list
            .split(',')
            .filter(|one| !one.is_empty())
            .flat_map(|one| ["<ows:Version>", one, "</ows:Version>"])
            .collect::<String>();
        let xml = parse_xml(
            format!("<wps:GetCapabilities xmlns:wps=\"http://www.opengis.net/wps/1.0.0\" xmlns:ows=\"http://www.opengis.net/ows/1.1\" service=\"WPS\"><wps:AcceptVersions>{versions}</wps:AcceptVersions></wps:GetCapabilities>").as_bytes(),
            &WpsLimits::default(),
        );
        for parsed in [kvp, xml] {
            match parsed {
                Ok(request) => assert!(accepted && request == WpsRequest::GetCapabilities),
                Err(error) => assert!(!accepted && error.code == "VersionNegotiationFailed"),
            }
        }
    }
}
