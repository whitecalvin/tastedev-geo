use super::{CrsId, FilterError, XmlNode};
use tastegeo_crs::AxisOrder;

pub(super) fn normalized(node: &XmlNode) -> Result<(XmlNode, Option<CrsId>), FilterError> {
    let mut node = node.clone();
    let mut crs = None;
    let mut unreferenced = false;
    normalize(
        &mut node,
        None,
        AxisOrder::EastNorth,
        None,
        &mut crs,
        &mut unreferenced,
    )?;
    Ok((node, crs))
}

fn normalize(
    node: &mut XmlNode,
    mut scope: Option<CrsId>,
    mut axis: AxisOrder,
    inherited_dimension: Option<usize>,
    canonical: &mut Option<CrsId>,
    unreferenced: &mut bool,
) -> Result<(), FilterError> {
    for name in ["srsName", "srsDimension"] {
        if node
            .attribute_namespaces
            .get(name)
            .is_some_and(Option::is_some)
        {
            return Err(FilterError::Syntax);
        }
    }
    if let Some(name) = node.attributes.get("srsName") {
        let (local, order) = tastegeo_crs::parse_gml_crs(name).map_err(|_| FilterError::Type)?;
        if *unreferenced || canonical.is_some_and(|root| !equivalent(root, local)) {
            // Do not silently combine coordinates in different reference systems.
            return Err(FilterError::Unsupported);
        }
        canonical.get_or_insert(local);
        scope = Some(local);
        axis = order;
    }
    let dimension = node
        .attributes
        .get("srsDimension")
        .map(|value| value.parse::<usize>().map_err(|_| FilterError::Syntax))
        .transpose()?
        .or(inherited_dimension);
    if dimension.is_some_and(|value| !matches!(value, 2 | 3)) {
        return Err(FilterError::Unsupported);
    }
    match node.name.as_str() {
        "pos" | "posList" | "lowerCorner" | "upperCorner" | "coordinates" => {
            if scope.is_none() {
                if canonical.is_some() {
                    return Err(FilterError::Unsupported);
                }
                *unreferenced = true;
            }
            normalize_coordinates(node, dimension, axis)?;
        }
        _ => {}
    }
    for child in &mut node.children {
        normalize(child, scope, axis, dimension, canonical, unreferenced)?;
    }
    Ok(())
}

fn equivalent(left: CrsId, right: CrsId) -> bool {
    left == right
        || matches!(
            (left, right),
            (CrsId::Crs84, CrsId::Epsg(4326)) | (CrsId::Epsg(4326), CrsId::Crs84)
        )
}

fn normalize_coordinates(
    node: &mut XmlNode,
    dimension: Option<usize>,
    axis: AxisOrder,
) -> Result<(), FilterError> {
    if !node.children.is_empty() {
        return Err(FilterError::Syntax);
    }
    if node.name == "coordinates" {
        return normalize_gml2(node, dimension, axis);
    }
    let mut values = node.text.split_whitespace().collect::<Vec<_>>();
    let dimension = dimension.unwrap_or_else(|| {
        if node.name == "pos" && values.len() == 3 {
            3
        } else {
            2
        }
    });
    if values.is_empty()
        || !values.len().is_multiple_of(dimension)
        || (node.name == "pos" && values.len() != dimension)
        || (matches!(node.name.as_str(), "lowerCorner" | "upperCorner") && values.len() != 2)
    {
        return Err(FilterError::Syntax);
    }
    if let Some(count) = node.attributes.get("count") {
        let count = count.parse::<usize>().map_err(|_| FilterError::Syntax)?;
        if count != values.len() / dimension {
            return Err(FilterError::Syntax);
        }
    }
    if axis == AxisOrder::NorthEast {
        for tuple in values.chunks_exact_mut(dimension) {
            tuple.swap(0, 1);
        }
        // Preserve numeric lexemes: expanding exponent notation could inflate bounded input.
        node.text = values.join(" ");
    }
    node.attributes
        .insert("srsDimension".into(), dimension.to_string());
    Ok(())
}

fn normalize_gml2(
    node: &mut XmlNode,
    dimension: Option<usize>,
    axis: AxisOrder,
) -> Result<(), FilterError> {
    let decimal = node.attributes.get("decimal").map_or(".", String::as_str);
    let cs = node.attributes.get("cs").map_or(",", String::as_str);
    let ts = node.attributes.get("ts").map_or(" ", String::as_str);
    if decimal != "."
        || cs.chars().count() != 1
        || ts.chars().count() != 1
        || cs == ts
        || decimal == cs
        || decimal == ts
    {
        return Err(FilterError::Unsupported);
    }
    let tuples = if ts == " " {
        node.text.split_whitespace().collect::<Vec<_>>()
    } else {
        node.text
            .split(ts)
            .filter(|value| !value.is_empty())
            .collect::<Vec<_>>()
    };
    if tuples.is_empty() {
        return Err(FilterError::Syntax);
    }
    let mut actual_dimension = dimension;
    let mut normalized = Vec::with_capacity(tuples.len());
    for tuple in tuples {
        let mut values = tuple.split(cs).collect::<Vec<_>>();
        if !matches!(values.len(), 2 | 3)
            || actual_dimension.is_some_and(|dimension| dimension != values.len())
        {
            return Err(FilterError::Syntax);
        }
        actual_dimension = Some(values.len());
        if axis == AxisOrder::NorthEast {
            values.swap(0, 1);
        }
        normalized.push(values.join(cs));
    }
    if axis == AxisOrder::NorthEast {
        node.text = normalized.join(ts);
    }
    Ok(())
}

pub(super) fn dimension(node: &XmlNode) -> Result<usize, FilterError> {
    node.attributes.get("srsDimension").map_or(Ok(2), |value| {
        value
            .parse::<usize>()
            .ok()
            .filter(|value| matches!(value, 2 | 3))
            .ok_or(FilterError::Syntax)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FilterLimits, parse_filter_xml, parse_gml_geometry, parse_xml_tree};
    use tastegeo_geometry::{Coordinate, Geometry};

    #[test]
    fn gml_axis_authority_input_and_short_names_decode_once() {
        for (name, pos) in [
            ("urn:ogc:def:crs:EPSG::4326", "37 127"),
            ("urn:x-ogc:def:crs:EPSG:4326", "37 127"),
            ("http://www.opengis.net/def/crs/EPSG/0/4326", "37 127"),
            ("EPSG:4326", "127 37"),
            ("CRS:84", "127 37"),
        ] {
            let xml = format!(r#"<Point srsName="{name}"><pos>{pos}</pos></Point>"#);
            let (geometry, _) =
                parse_gml_geometry(xml.as_bytes(), FilterLimits::default()).unwrap();
            assert_eq!(geometry, Geometry::Point(Some(Coordinate::xy(127.0, 37.0))));
        }
    }

    #[test]
    fn gml_axis_dimension_and_nested_overrides_preserve_z() {
        let xml=br#"<MultiGeometry srsName="urn:ogc:def:crs:EPSG::4326" srsDimension="3"><geometryMember><Point><pos>37 127 5</pos></Point></geometryMember><geometryMember><MultiCurve srsName="EPSG:4326"><curveMember><LineString><posList count="2">127 37 5 128 38 6</posList></LineString></curveMember></MultiCurve></geometryMember></MultiGeometry>"#;
        let (geometry, crs) = parse_gml_geometry(xml, FilterLimits::default()).unwrap();
        assert_eq!(crs, Some(CrsId::Epsg(4326)));
        let a = Coordinate {
            x: 127.0,
            y: 37.0,
            z: Some(5.0),
        };
        let b = Coordinate {
            x: 128.0,
            y: 38.0,
            z: Some(6.0),
        };
        assert_eq!(
            geometry,
            Geometry::GeometryCollection(vec![
                Geometry::Point(Some(a)),
                Geometry::MultiLineString(vec![vec![a, b]])
            ])
        );
        let xml=br#"<LineString srsName="urn:ogc:def:crs:EPSG::4326"><coordinates cs=";" ts="|">37;127;5|38;128;6</coordinates></LineString>"#;
        assert_eq!(
            parse_gml_geometry(xml, FilterLimits::default()).unwrap().0,
            Geometry::LineString(vec![a, b])
        );
    }

    #[test]
    fn gml_axis_spatial_distance_and_bbox_share_internal_xy() {
        let point = r#"<Point srsName="urn:ogc:def:crs:EPSG::4326"><pos>37 127</pos></Point>"#;
        for operation in ["Intersects", "DWithin"] {
            let distance = if operation == "DWithin" {
                r#"<Distance uom="degree">1</Distance>"#
            } else {
                ""
            };
            let xml = format!(
                "<Filter><{operation}><PropertyName>geom</PropertyName>{point}{distance}</{operation}></Filter>"
            );
            let expression = parse_filter_xml(xml.as_bytes(), FilterLimits::default()).unwrap();
            let (crate::Expression::Spatial { geometry, .. }
            | crate::Expression::Distance { geometry, .. }) = expression
            else {
                panic!("wrong spatial expression")
            };
            assert_eq!(geometry, Geometry::Point(Some(Coordinate::xy(127.0, 37.0))));
        }
        let xml=br#"<Filter><BBOX><PropertyName>geom</PropertyName><Envelope srsName="urn:ogc:def:crs:EPSG::4326"><lowerCorner>36 126</lowerCorner><upperCorner>38 128</upperCorner></Envelope></BBOX></Filter>"#;
        let crate::Expression::Bbox { envelope, .. } =
            parse_filter_xml(xml, FilterLimits::default()).unwrap()
        else {
            panic!("wrong bbox expression")
        };
        assert_eq!(
            envelope,
            tastegeo_geometry::Envelope::new(126.0, 36.0, 128.0, 38.0)
        );
    }

    #[test]
    fn gml_axis_reordering_does_not_expand_exponents_or_mutate_input_tree() {
        let xml = br#"<Point srsName="urn:ogc:def:crs:EPSG::4326"><pos>-1e-300 1e1</pos></Point>"#;
        let root = parse_xml_tree(xml, FilterLimits::default()).unwrap();
        let (result, _) = normalized(&root).unwrap();
        assert_eq!(result.children[0].text, "1e1 -1e-300");
        assert_eq!(root.children[0].text, "-1e-300 1e1");
    }

    #[test]
    fn gml_axis_malformed_dimensions_mixed_crs_and_foreign_attributes_fail_closed() {
        for xml in [
            r#"<Point srsDimension="4"><pos>1 2 3 4</pos></Point>"#,
            r#"<LineString srsDimension="3"><posList>1 2 3 4</posList></LineString>"#,
            r#"<LineString srsDimension="3"><posList count="3">1 2 3 4 5 6</posList></LineString>"#,
            r#"<MultiGeometry srsName="EPSG:4326"><geometryMember><Point srsName="EPSG:3857"><pos>1 2</pos></Point></geometryMember></MultiGeometry>"#,
            r#"<Point xmlns:x="urn:foreign" x:srsName="urn:ogc:def:crs:EPSG::4326"><pos>37 127</pos></Point>"#,
        ] {
            assert!(
                parse_gml_geometry(xml.as_bytes(), FilterLimits::default()).is_err(),
                "{xml}"
            );
        }
    }
}
