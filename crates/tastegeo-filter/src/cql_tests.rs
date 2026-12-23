use tastegeo_datastore_api::{AttributeDescriptor, Value};

use super::*;

/// Five features: a full one, one with other values, two that differ in a word and one whose
/// values are all absent.
fn rows() -> (FeatureType, Vec<Feature>) {
    let types = [
        ("name", DataType::String),
        ("n", DataType::Int32),
        ("v", DataType::Float64),
        ("b", DataType::Boolean),
        ("d", DataType::Date),
        ("ts", DataType::DateTime),
        ("geom", DataType::Geometry),
    ];
    let schema = FeatureType {
        name: "pts".to_owned(),
        attributes: types
            .iter()
            .map(|(name, data_type)| AttributeDescriptor {
                name: (*name).to_owned(),
                data_type: *data_type,
                nullable: true,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            })
            .collect(),
        geometry_attribute: Some("geom".to_owned()),
        crs: Some(CrsId::Epsg(4326)),
    };
    let row = |id: &str, values: Vec<Value>| Feature {
        id: id.to_owned(),
        values: types
            .iter()
            .map(|(name, _)| (*name).to_owned())
            .zip(values)
            .collect(),
    };
    let full = |name: &str, n: i32, v: f64, b: bool, day: &str, time: &str| {
        vec![
            Value::String(name.to_owned()),
            Value::Int32(n),
            Value::Float64(v),
            Value::Boolean(b),
            Value::Date(day.to_owned()),
            Value::DateTime(format!("{day}T{time}Z")),
            Value::Geometry(Geometry::Point(Some(tastegeo_geometry::Coordinate::xy(
                f64::from(n),
                f64::from(n),
            )))),
        ]
    };
    let rows = vec![
        row("1", full("Alpha", 1, 1.5, true, "2020-01-01", "00:00:00")),
        row("2", full("beta", 2, -2.5, false, "2020-02-15", "12:30:00")),
        row(
            "3",
            full("Gamma ray", 3, 3.0, true, "2020-03-01", "06:00:00"),
        ),
        row("4", full("서울", 4, 4.49, false, "2021-01-01", "00:00:00")),
        row("5", vec![Value::Null; 7]),
    ];
    (schema, rows)
}

#[test]
fn cql_conditions_find_the_features_geoserver_finds() {
    let (schema, rows) = rows();
    for (cql, wanted) in [
        // An absent value differs from every value.
        ("n <> 1", "2345"),
        ("n NOT IN (1, 2)", "345"),
        ("n NOT BETWEEN 2 AND 3", "145"),
        ("name NOT LIKE '%a'", "345"),
        ("NOT (b = true)", "245"),
        ("strLength(name) <> 5", "2345"),
        ("n + 1 <> 2", "2345"),
        // Values on either side, arithmetic and conversions.
        ("2 < n", "34"),
        ("1 = 1", "12345"),
        ("n = v", "3"),
        ("(n + 1) * 2 > 6", "34"),
        ("n - 1 - 1 = 1", "3"),
        ("[n = 1 OR n = 2] AND b == true", "1"),
        ("((n = 1) OR ((n = 2)))", "12"),
        ("n BETWEEN 1 AND v", "134"),
        ("n = '1'", "1"),
        ("n > 2.5", "34"),
        ("b = 'true'", "13"),
        ("name = 1", ""),
        ("v / (n - n) = 1", ""),
        // Functions.
        ("strToLowerCase(name) = 'alpha'", "1"),
        ("strToLowerCase(name) IN ('alpha', 'beta')", "12"),
        ("strToLowerCase(name) IS NULL", "5"),
        ("strToLowerCase(strSubstring(name, 0, 1)) LIKE 'g%'", "3"),
        ("strSubstringStart(name, 1) = '울'", "4"),
        ("strIndexOf(name, '울') = 1", "4"),
        ("strLastIndexOf(name, 'a') = 7", "3"),
        ("Concatenate(name, '-', n) = 'beta-2'", "2"),
        ("strCapitalize(name) = 'Gamma Ray'", "3"),
        ("strMatches(name, '.*a') = true", "12"),
        ("max(n, 3) = 3", "123"),
        ("abs(v) = 2", "2"),
        ("rint(v) = 2 OR round(v) = 4", "14"),
        ("IEEEremainder(n, 2) = 0", "24"),
        ("sin(n) > 0.9 OR log(n) > 1.3", "24"),
        ("log(n - 1) < 0 OR asin(n) > 0", "1"),
        ("round(toDegrees(pi())) = n + 179", "1"),
        ("atan2(n, n) < 1", "1234"),
        ("isNull(name) = true", "5"),
        ("not(b) = true", "245"),
        ("in2(n, 1, 2) = true", "12"),
        ("if_then_else(isNull(name), 'none', name) = 'none'", "5"),
        ("parseInt('3') = n", "3"),
        ("parseDouble(name) = 1", ""),
        ("dateParse('yyyy-MM-dd', '2020-01-01') = d", "1"),
        ("dateFormat('yyyy/MM', ts) = '2020/02'", "2"),
        // Time.
        ("ts BEFORE 2020-02-01T00:00:00Z", "1"),
        ("ts AFTER 2020-02-15T21:30:00+09:00", "34"),
        ("ts AFTER 2020-02-15T21:30:00+0900", "34"),
        ("ts DURING 2020-01-01T00:00:00Z/P2M", "12"),
        ("ts DURING P1M/2020-03-01T06:00:00Z", "23"),
        ("ts BEFORE OR DURING 2020-01-01T00:00:00Z/P45DT13H", "12"),
        ("ts DURING OR AFTER 2020-02-01T00:00:00Z/P1D", "234"),
        ("ts AFTER 2020-01-01T00:00:00Z/2020-12-31T00:00:00Z", "4"),
        ("ts TEQUALS 2020-01-01T00:00:00Z", "1"),
        ("d = 2020-01-01", "1"),
        ("d BETWEEN 2020-01-01 AND 2020-02-28", "12"),
        // Space.
        ("INTERSECTS(geom, ENVELOPE(0, 2, 0, 9))", "12"),
        ("INTERSECTS(geom, buffer(POINT(1 1), 0.5))", "1"),
        (
            "EQUALS(geom, POINT(2 2)) OR TOUCHES(geom, LINESTRING(3 3, 9 9))",
            "23",
        ),
        ("DWITHIN(geom, POINT(1 1), 160, kilometers)", "12"),
        ("DWITHIN(geom, POINT(1 1), 100, statute miles)", "12"),
        ("DWITHIN(geom, POINT(1 1), 80, nautical miles)", "1"),
        ("BEYOND(geom, POINT(1 1), 160000, meters)", "34"),
        ("getX(geom) > 2 AND distance(geom, POINT(4 4)) < 1", "4"),
        ("geometryType(geom) = 'Point'", "1234"),
    ] {
        let expression = parse_cql(cql, FilterLimits::default())
            .unwrap_or_else(|error| panic!("{cql}: {error}"));
        let found = rows
            .iter()
            .filter(|row| {
                evaluate(&expression, row, &schema).unwrap_or_else(|error| panic!("{cql}: {error}"))
            })
            .map(|row| row.id.as_str())
            .collect::<String>();
        assert_eq!(found, wanted, "{cql}");
    }
}

#[test]
fn cql_functions_written_as_xml_read_back_the_same() {
    let (schema, rows) = rows();
    for cql in [
        "strToLowerCase(name) LIKE 'g%'",
        "(n + 1) * 2 > 6",
        "strMatches(name, '.*a') = true",
        "strToLowerCase(name) IN ('alpha', 'a<b')",
        "strLength(name) + n BETWEEN 6 AND 7",
        "strToLowerCase(name) IS NULL",
        "strLength(name) = 1 + 4",
    ] {
        let expression = parse_cql(cql, FilterLimits::default()).unwrap();
        for typed in [false, true] {
            for prefix in ["ogc", "fes"] {
                let Expression::Value(mut value) = expression.clone() else {
                    panic!("{cql} is not a value expression");
                };
                if typed {
                    value = value.typed(&schema).unwrap();
                }
                let mut xml = String::new();
                value.write_filter_xml(&mut xml, prefix).unwrap();
                let xml = format!(
                    "<{prefix}:Filter xmlns:ogc=\"http://www.opengis.net/ogc\" xmlns:fes=\"http://www.opengis.net/fes/2.0\">{xml}</{prefix}:Filter>"
                );
                let read = parse_filter_xml(xml.as_bytes(), FilterLimits::default())
                    .unwrap_or_else(|error| panic!("{error}: {xml}"));
                for row in &rows {
                    assert_eq!(
                        evaluate(&read, row, &schema).unwrap(),
                        evaluate(&expression, row, &schema).unwrap(),
                        "{xml}"
                    );
                }
            }
        }
    }
}

#[test]
fn cql_limits_hold_for_values() {
    let nested = |open: &str, close: &str, count: usize| {
        format!("{}n{} = 1", open.repeat(count), close.repeat(count))
    };
    for cql in [
        nested("(", ")", 40),
        nested("strTrim(", ")", 40),
        format!("n = 1{}", " + 1".repeat(2000)),
    ] {
        assert_eq!(
            parse_cql(&cql, FilterLimits::default()),
            Err(FilterError::LimitExceeded)
        );
    }
    for cql in [
        "nofunc(name) = 1",
        "strLength(name, 1) = 1",
        "ts AFTER 2020-13-01T00:00:00Z",
        "ts DURING 2020-01-01T00:00:00Z",
        "ts DURING 2020-01-01T00:00:00Z/P",
        "INTERSECTS(geom, ENVELOPE(0, 2, 0))",
        "-n = 1",
    ] {
        assert!(parse_cql(cql, FilterLimits::default()).is_err(), "{cql}");
    }
    let (schema, _) = rows();
    for cql in [
        "geom = 1",
        "d = 'x'",
        "strMatches(name, '(') = true",
        "other = 1",
    ] {
        let expression = parse_cql(cql, FilterLimits::default()).unwrap();
        assert_eq!(lower(&expression, &schema), Err(FilterError::Type), "{cql}");
    }
}

#[test]
fn cql_geometries_follow_the_axis_order_unless_they_name_their_own() {
    let parse = |cql: &str, order| parse_cql_with_axes(cql, FilterLimits::default(), order);
    for (north_first, east_first) in [
        ("CONTAINS(geom, POINT(1 7))", "CONTAINS(geom, POINT(7 1))"),
        (
            "distance(geom, LINESTRING(1 7, 2 8)) < 1",
            "distance(geom, LINESTRING(7 1, 8 2)) < 1",
        ),
        (
            "CONTAINS(geom, SRID=4326;POINT(7 1))",
            "CONTAINS(geom, SRID=4326;POINT(7 1))",
        ),
        (
            "INTERSECTS(geom, ENVELOPE(6, 7, 0, 1))",
            "INTERSECTS(geom, ENVELOPE(6, 7, 0, 1))",
        ),
    ] {
        assert_eq!(
            parse(north_first, AxisOrder::NorthEast).unwrap(),
            parse(east_first, AxisOrder::EastNorth).unwrap()
        );
    }
}
