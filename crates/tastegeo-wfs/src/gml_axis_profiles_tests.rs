use super::*;

#[test]
fn gml_scalar_text_preserves_backslashes_quotes_and_xml_newlines() {
    let value="a\\b \"quoted\" & <value>\r\n\t서울";
    let (plan,schema,mut row)=fixture("2.0.0",None,Geometry::Point(Some(Coordinate::xy(127.0,37.0))));
    row.values.insert("name".into(),Value::String(value.into()));
    let xml=encode_gml_feature(&plan,&schema,&row).unwrap();
    assert!(xml.contains("a\\b &quot;quoted&quot; &amp; &lt;value&gt;&#13;\n\t서울"),"{xml}");
    let property=GetPropertyValuePlan {feature:plan,value_reference:"name".into(),value_prefix:Some("demo".into()),feature_id:false};
    let member=encode_property_value_member(&property,&schema,&row).unwrap();
    assert!(member.contains("a\\b &quot;quoted&quot; &amp; &lt;value&gt;&#13;\n\t서울"));
    for invalid in ["zero\0byte","control\u{b}","invalid\u{ffff}"] {
        row.values.insert("name".into(),Value::String(invalid.into()));
        assert!(encode_gml_feature(&property.feature,&schema,&row).is_err());
        assert!(encode_property_value_member(&property,&schema,&row).is_err());
    }
}

#[test]
fn gml_axis_bbox_defaults_and_explicit_syntax_follow_reference() {
    let expected=Envelope::new(126.0,36.0,128.0,38.0);
    for version in [V100,V110,V200] {
        for value in ["126,36,128,38,EPSG:4326", "36,126,38,128,urn:ogc:def:crs:EPSG::4326",
            "36,126,38,128,urn:x-ogc:def:crs:EPSG:4326", "36,126,38,128,http://www.opengis.net/def/crs/EPSG/0/4326", "36,126,38,128,http://www.opengis.net/gml/srs/epsg.xml#4326"] {
            assert_eq!(parse_bbox(value,version).unwrap().0,expected);
        }
        let default=if version==V100 {"126,36,128,38"} else {"36,126,38,128"};
        assert_eq!(parse_bbox(default,version).unwrap().0,expected);
    }
}

fn fixture(version: &str, requested: Option<&str>, geometry: Geometry) -> (GetFeaturePlan, FeatureType, Feature) {
    let mut query = form_urlencoded::Serializer::new(String::new());
    query.append_pair("SERVICE", "WFS").append_pair("REQUEST", "GetFeature")
        .append_pair("VERSION", version).append_pair("TYPENAME", "demo:roads");
    if let Some(name) = requested { query.append_pair("SRSNAME", name); }
    let request = context(query.finish().as_bytes());
    let mut plan = plan_get_feature(&request, 10).unwrap();
    let mut schema = catalog().feature_types.remove(0).schema;
    schema.crs = Some(tastegeo_crs::CrsId::Epsg(4326));
    plan.feature_namespace_uri = Some("urn:demo&roads".into());
    let feature = Feature { id:"roads.axis".into(), values:BTreeMap::from([
        ("geom".into(),Value::Geometry(geometry)), ("name".into(),Value::String("axis".into()))]) };
    (plan, schema, feature)
}

#[test]
fn gml_axis_default_and_explicit_profiles_follow_frozen_geoserver() {
    let point = Geometry::Point(Some(Coordinate { x:127.0,y:37.0,z:Some(5.0) }));
    for version in ["1.0.0","1.1.0","2.0.0"] {
        for requested in [None,Some("EPSG:4326"),Some("urn:ogc:def:crs:EPSG::4326"),
            Some("urn:x-ogc:def:crs:EPSG:4326"),Some("http://www.opengis.net/def/crs/EPSG/0/4326"),
            Some("CRS:84"),Some("urn:ogc:def:crs:OGC:1.3:CRS84")] {
            let (plan,schema,feature)=fixture(version,requested,point.clone());
            let before=feature.clone();
            let xml=encode_gml_feature(&plan,&schema,&feature).unwrap();
            let xy=matches!(requested,Some("EPSG:4326"|"CRS:84"|"urn:ogc:def:crs:OGC:1.3:CRS84")) || (requested.is_none() && version=="1.0.0");
            let pos=match (version,xy) { ("1.0.0",true)=>"127,37,5",("1.0.0",false)=>"37,127,5",(_,true)=>"127 37 5",(_,false)=>"37 127 5" };
            assert!(xml.contains(pos),"{version} {requested:?}: {xml}");
            let name=if version=="1.0.0" || (requested.is_some() && xy) {"http://www.opengis.net/gml/srs/epsg.xml#4326"}
                else if version=="1.1.0" {"urn:x-ogc:def:crs:EPSG:4326"} else {"urn:ogc:def:crs:EPSG::4326"};
            assert!(xml.contains(&format!("srsName=\"{name}\"")),"{xml}");
            assert_eq!(feature,before,"serialization must not mutate source coordinates");
        }
    }
}

#[test]
fn gml_axis_property_values_share_feature_output_policy() {
    for requested in [None,Some("EPSG:4326"),Some("urn:ogc:def:crs:EPSG::4326")] {
        let (feature,schema,row)=fixture("2.0.0",requested,Geometry::Point(Some(Coordinate::xy(127.0,37.0))));
        let plan=GetPropertyValuePlan {feature,value_reference:"geom".into(),value_prefix:Some("demo".into()),feature_id:false};
        let xml=encode_property_value_member(&plan,&schema,&row).unwrap();
        let pos=if requested==Some("EPSG:4326") {"127 37"} else {"37 127"};
        assert!(xml.contains(&format!("<gml:pos>{pos}</gml:pos>")),"{xml}");
    }
}

#[test]
fn gml_axis_nested_geometries_preserve_z_and_apply_order_once() {
    let a=Coordinate {x:127.0,y:37.0,z:Some(5.0)};
    let b=Coordinate {x:128.0,y:38.0,z:Some(6.0)};
    let c=Coordinate {x:128.0,y:37.0,z:Some(5.0)};
    let ring=vec![a,c,b,a];
    let geometry=Geometry::GeometryCollection(vec![Geometry::Point(Some(a)),
        Geometry::MultiPoint(vec![Some(a),Some(b)]),Geometry::MultiLineString(vec![vec![a,b]]),
        Geometry::MultiPolygon(vec![vec![ring]])]);
    let (plan,schema,row)=fixture("2.0.0",None,geometry);
    let xml=encode_gml_feature(&plan,&schema,&row).unwrap();
    for value in ["<gml:pos>37 127 5</gml:pos>","<gml:pos>38 128 6</gml:pos>",
        "<gml:posList>37 127 5 38 128 6</gml:posList>","srsDimension=\"3\""] {
        assert!(xml.contains(value),"{xml}");
    }
    assert!(!xml.contains("<gml:pos>127 37 5</gml:pos>"));
}

#[test]
fn gml_axis_transaction_authority_uris_decode_once_in_all_protocols() {
    let mut catalog=catalog();catalog.feature_types[0].schema.crs=Some(tastegeo_crs::CrsId::Epsg(4326));
    for version in ["1.0.0","1.1.0","2.0.0"] {
        for crs in ["urn:ogc:def:crs:EPSG::4326","urn:x-ogc:def:crs:EPSG:4326","http://www.opengis.net/def/crs/EPSG/0/4326"] {
            let ns=if version=="2.0.0" {"http://www.opengis.net/wfs/2.0"} else {"http://www.opengis.net/wfs"};
            let property=if version=="2.0.0" {"ValueReference"} else {"Name"};
            let filter=if version=="2.0.0" {r#"<fes:Filter><fes:ResourceId rid="roads.1"/></fes:Filter>"#} else {r#"<ogc:Filter><ogc:FeatureId fid="roads.1"/></ogc:Filter>"#};
            let xml=format!(r#"<wfs:Transaction xmlns:wfs="{ns}" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:demo="urn:demo&amp;roads" xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:ogc="http://www.opengis.net/ogc" service="WFS" version="{version}"><wfs:Update typeName="demo:roads"><wfs:Property><wfs:{property}>geom</wfs:{property}><wfs:Value><gml:Point srsName="{crs}" srsDimension="3"><gml:pos>37 127 5</gml:pos></gml:Point></wfs:Value></wfs:Property>{filter}</wfs:Update></wfs:Transaction>"#);
            let plan=parse_transaction_xml(xml.as_bytes(),&catalog,TransactionXmlLimits::default()).unwrap();
            let TransactionOperation::Update {values,..}=&plan.operations[0] else {panic!("expected update")};
            assert_eq!(values["geom"],Value::Geometry(Geometry::Point(Some(Coordinate {x:127.0,y:37.0,z:Some(5.0)}))));
        }
    }
}

#[test]
fn gml_legacy_url_mutation_domain_depends_on_protocol() {
    let mut catalog = catalog();
    catalog.feature_types[0].schema.crs = Some(tastegeo_crs::CrsId::Epsg(4326));
    for version in ["1.0.0", "1.1.0", "2.0.0"] {
        for (name, coordinates, valid) in [
            ("http://www.opengis.net/gml/srs/epsg.xml#4326", "127 37", true),
            ("http://www.opengis.net/gml/srs/epsg.xml#4326", "37 127", version == "2.0.0"),
            ("EPSG:4326", "37 127", true),
        ] {
            let modern = version == "2.0.0";
            let wfs = if modern {"http://www.opengis.net/wfs/2.0"} else {"http://www.opengis.net/wfs"};
            let gml = if modern {"http://www.opengis.net/gml/3.2"} else {"http://www.opengis.net/gml"};
            let property = if modern {"ValueReference"} else {"Name"};
            let filter = if modern {r#"<fes:Filter><fes:ResourceId rid="roads.1"/></fes:Filter>"#} else {r#"<ogc:Filter><ogc:FeatureId fid="roads.1"/></ogc:Filter>"#};
            let position = if version == "1.0.0" {format!("<gml:coordinates>{}</gml:coordinates>",coordinates.replace(' ',","))} else {format!("<gml:pos>{coordinates}</gml:pos>")};
            let xml = format!(r#"<wfs:Transaction xmlns:wfs="{wfs}" xmlns:gml="{gml}" xmlns:demo="urn:demo&amp;roads" xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:ogc="http://www.opengis.net/ogc" service="WFS" version="{version}"><wfs:Update typeName="demo:roads"><wfs:Property><wfs:{property}>geom</wfs:{property}><wfs:Value><gml:Point srsName="{name}">{position}</gml:Point></wfs:Value></wfs:Property>{filter}</wfs:Update></wfs:Transaction>"#);
            let result = parse_transaction_xml(xml.as_bytes(), &catalog, TransactionXmlLimits::default());
            assert_eq!(result.is_ok(), valid, "{version} {name} {coordinates}: {result:?}");
            if let Ok(plan) = result {
                let TransactionOperation::Update {values,..} = &plan.operations[0] else {panic!("expected update")};
                let mut xy = coordinates.split_whitespace().map(|s|s.parse::<f64>().unwrap());
                assert_eq!(values["geom"], Value::Geometry(Geometry::Point(Some(Coordinate::xy(xy.next().unwrap(),xy.next().unwrap())))));
            }
        }
    }
}

#[test]
fn gml_crs84_uri_metadata_follows_protocol_and_requested_form() {
    for version in ["1.0.0", "1.1.0", "2.0.0"] {
        for crs in ["urn:x-ogc:def:crs:OGC:1.3:CRS84", "http://www.opengis.net/def/crs/OGC/1.3/CRS84", "http://www.opengis.net/gml/srs/ogc.xml#84"] {
            let (plan,schema,row) = fixture(version,Some(crs),Geometry::Point(Some(Coordinate::xy(127.0,37.0))));
            let xml = encode_gml_feature(&plan,&schema,&row).unwrap();
            let name = if version == "1.0.0" && crs.starts_with("http:") {"http://www.opengis.net/gml/srs/ogc.xml#84"} else {"http://www.opengis.net/gml/srs/epsg.xml#4326"};
            assert!(xml.contains(&format!("srsName=\"{name}\"")),"{xml}");
            assert!(xml.contains(if version == "1.0.0" {"127,37"} else {"127 37"}),"{xml}");
        }
    }
}

#[test]
fn feature_bounding_writes_each_features_own_bounds() {
    let line = Geometry::LineString(vec![Coordinate::xy(126.0, 36.0), Coordinate::xy(128.0, 37.5)]);
    for (version, bounds) in [
        ("1.0.0", "<gml:boundedBy><gml:Box srsName=\"http://www.opengis.net/gml/srs/epsg.xml#4326\"><gml:coordinates decimal=\".\" cs=\",\" ts=\" \">126,36 128,37.5</gml:coordinates></gml:Box></gml:boundedBy>"),
        ("1.1.0", "<gml:boundedBy><gml:Envelope srsName=\"urn:x-ogc:def:crs:EPSG:4326\" srsDimension=\"2\"><gml:lowerCorner>36 126</gml:lowerCorner><gml:upperCorner>37.5 128</gml:upperCorner></gml:Envelope></gml:boundedBy>"),
        ("2.0.0", "<gml:boundedBy><gml:Envelope srsName=\"urn:ogc:def:crs:EPSG::4326\" srsDimension=\"2\"><gml:lowerCorner>36 126</gml:lowerCorner><gml:upperCorner>37.5 128</gml:upperCorner></gml:Envelope></gml:boundedBy>"),
    ] {
        let (mut plan, mut schema, feature) = fixture(version, None, line.clone());
        assert!(!encode_gml_feature(&plan, &schema, &feature).unwrap().contains("boundedBy"));
        plan.feature_bounding = true;
        let xml = encode_gml_feature(&plan, &schema, &feature).unwrap();
        assert_eq!(xml.matches(bounds).count(), 1, "{xml}");
        assert!(xml.find("boundedBy").unwrap() < xml.find("<demo:").map_or(usize::MAX, |start| {
            start + 1 + xml[start + 1..].find("<demo:").unwrap()
        }), "{xml}");
        let mut empty = feature.clone();
        empty.values.insert("geom".into(), Value::Null);
        schema.attributes.iter_mut().for_each(|one| one.nullable = true);
        assert!(!encode_gml_feature(&plan, &schema, &empty).unwrap().contains("boundedBy"));
        // A `boundedBy` column without a value is filled in, one with a value is kept.
        let mut column = schema.attributes[0].clone();
        column.name = "boundedBy".into();
        schema.attributes.insert(0, column);
        let xml = encode_gml_feature(&plan, &schema, &feature).unwrap();
        assert_eq!(xml.matches("<gml:boundedBy>").count(), 1, "{xml}");
        assert!(xml.contains(bounds), "{xml}");
        let mut own = feature.clone();
        own.values.insert("boundedBy".into(), Value::Geometry(Geometry::Point(Some(Coordinate::xy(1.0, 2.0)))));
        let xml = encode_gml_feature(&plan, &schema, &own).unwrap();
        assert_eq!(xml.matches("<gml:boundedBy>").count(), 1, "{xml}");
        assert!(!xml.contains(bounds), "{xml}");
    }
    let (_, schema, feature) = fixture("2.0.0", None, line);
    for bounding in [false, true] {
        let json: serde_json::Value = serde_json::from_slice(
            &encode_geojson_feature(&schema, &feature, SchemaEncodingProfile::ExplicitApplicationSchema, bounding).unwrap(),
        )
        .unwrap();
        assert_eq!(json.get("bbox"), bounding.then(|| serde_json::json!([126.0, 36.0, 128.0, 37.5])).as_ref());
    }
}
