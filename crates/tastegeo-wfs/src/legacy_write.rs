use super::*;

pub(super) fn supported(version: Version) -> bool {
    version == V100 || version == V110 || is_wfs20(version)
}

pub(super) fn request_version(context: &RequestContext) -> Result<Version, WfsError> {
    let version = context.version.unwrap_or(V200);
    supported(version)
        .then_some(version)
        .ok_or(WfsError::UnsupportedVersion)
}

pub(super) fn normalize_transaction(
    root: &mut TransactionXmlNode,
    version: Version,
) -> Result<(), WfsError> {
    if !matches!(version, V100 | V110) {
        return Ok(());
    }
    if root.attributes.contains_key("lockId") {
        return Err(WfsError::InvalidParameter("LOCKID"));
    }
    let mut token = None;
    for child in &root.children {
        if child.name == "Replace" {
            return Err(WfsError::InvalidOperation);
        }
        if child.name == "LockId" {
            if token.is_some()
                || !child.attributes.is_empty()
                || !child.children.is_empty()
                || child.text.is_empty()
                || child.text.len() > 256
                || !safe_lock_component(&child.text)
            {
                return Err(WfsError::InvalidParameter("LOCKID"));
            }
            token = Some(child.text.clone());
        }
    }
    if version == V110 {
        normalize_geometry_nodes(root, false, None, false)?;
    }
    root.children.retain(|child| child.name != "LockId");
    if let Some(token) = token {
        root.attributes.insert("lockId".into(), token);
    }
    Ok(())
}

pub(super) fn duration(value: Option<&str>, version: Version) -> Result<Duration, WfsError> {
    if is_wfs20(version) {
        return lock_duration(value);
    }
    let minutes = value
        .map(str::parse::<u64>)
        .transpose()
        .map_err(|_| WfsError::InvalidParameter("EXPIRY"))?
        .unwrap_or(5);
    let seconds = minutes
        .checked_mul(60)
        .filter(|v| *v > 0)
        .ok_or(WfsError::InvalidParameter("EXPIRY"))?;
    Ok(Duration::from_secs(seconds))
}

pub(super) fn normalize_lock(
    root: &mut TransactionXmlNode,
    version: Version,
) -> Result<(), WfsError> {
    if is_wfs20(version) {
        return Ok(());
    }
    if root.attributes.contains_key("lockId") {
        return Err(WfsError::InvalidParameter("LOCKID"));
    }
    if version == V110 {
        normalize_geometry_nodes(root, false, None, false)?;
    }
    if root.name == "LockFeature" {
        for child in &mut root.children {
            if child.name != "Lock" {
                return Err(WfsError::InvalidQuery);
            }
            "Query".clone_into(&mut child.name);
        }
    }
    if let Some(value) = root.attributes.remove("maxFeatures")
        && root.attributes.insert("count".into(), value).is_some()
    {
        return Err(WfsError::InvalidParameter("COUNT"));
    }
    Ok(())
}

pub(super) fn transaction_response(
    summary: &TransactionSummary,
    version: Version,
    limit: usize,
) -> Result<FeatureResponse, WfsError> {
    let root = if version == V100 {
        "WFS_TransactionResponse"
    } else {
        "TransactionResponse"
    };
    let mut xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wfs:{root} xmlns:wfs=\"http://www.opengis.net/wfs\" xmlns:ogc=\"http://www.opengis.net/ogc\" version=\"{version}\">"
    );
    if version == V110 {
        write!(xml,"<wfs:TransactionSummary><wfs:totalInserted>{}</wfs:totalInserted><wfs:totalUpdated>{}</wfs:totalUpdated><wfs:totalDeleted>{}</wfs:totalDeleted></wfs:TransactionSummary>",summary.inserted,summary.updated,summary.deleted).expect("String write");
        if !summary.inserted_ids.is_empty() {
            xml.push_str("<wfs:InsertResults>");
        }
    }
    for id in &summary.inserted_ids {
        xml.push_str(if version == V100 {
            "<wfs:InsertResult><ogc:FeatureId fid=\""
        } else {
            "<wfs:Feature><ogc:FeatureId fid=\""
        });
        escape_xml(&mut xml, id);
        xml.push_str(if version == V100 {
            "\"/></wfs:InsertResult>"
        } else {
            "\"/></wfs:Feature>"
        });
    }
    if version == V100 {
        xml.push_str("<wfs:TransactionResult><wfs:Status><wfs:SUCCESS/></wfs:Status></wfs:TransactionResult>");
    } else if !summary.inserted_ids.is_empty() {
        xml.push_str("</wfs:InsertResults>");
    }
    write!(xml, "</wfs:{root}>").expect("String write");
    Ok(FeatureResponse {
        content_type: "text/xml",
        body: bounded(xml, limit)?,
    })
}

pub(super) fn lock_response(
    result: &LockFeatureResult,
    version: Version,
    limit: usize,
) -> Result<FeatureResponse, WfsError> {
    let root = if version == V100 {
        "WFS_LockFeatureResponse"
    } else {
        "LockFeatureResponse"
    };
    let mut xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wfs:{root} xmlns:wfs=\"http://www.opengis.net/wfs\" xmlns:ogc=\"http://www.opengis.net/ogc\"><wfs:LockId>"
    );
    escape_xml(&mut xml, &result.lock_id);
    xml.push_str("</wfs:LockId>");
    for (name, ids) in [
        ("FeaturesLocked", &result.resource_ids),
        ("FeaturesNotLocked", &result.not_locked_resource_ids),
    ] {
        if ids.is_empty() && name == "FeaturesNotLocked" {
            continue;
        }
        write!(xml, "<wfs:{name}>").expect("String write");
        for id in ids {
            xml.push_str("<ogc:FeatureId fid=\"");
            escape_xml(&mut xml, id);
            xml.push_str("\"/>");
        }
        write!(xml, "</wfs:{name}>").expect("String write");
    }
    write!(xml, "</wfs:{root}>").expect("String write");
    Ok(FeatureResponse {
        content_type: "text/xml",
        body: bounded(xml, limit)?,
    })
}

pub(super) fn locked_features(
    groups: &[GetFeatureWithLockSnapshotGroup],
    token: &str,
    limit: usize,
) -> Result<FeatureResponse, WfsError> {
    let first = groups.first().ok_or(WfsError::InvalidQuery)?;
    let version = first.feature.version;
    let mut namespaces = std::collections::BTreeMap::new();
    for g in groups {
        if g.feature.version != version {
            return Err(WfsError::InvalidQuery);
        }
        let prefix = feature_prefix(&g.feature).to_owned();
        let uri = g
            .feature
            .feature_namespace_uri
            .as_deref()
            .unwrap_or("urn:geoserver-rs");
        if matches!(prefix.as_str(), "wfs" | "gml" | "xsi")
            || namespaces.insert(prefix, uri).is_some_and(|v| v != uri)
        {
            return Err(WfsError::InvalidQuery);
        }
    }
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wfs:FeatureCollection xmlns:wfs=\"http://www.opengis.net/wfs\" xmlns:gml=\"http://www.opengis.net/gml\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"",
    );
    for (prefix, uri) in namespaces {
        xml.push_str(" xmlns:");
        escape_xml(&mut xml, &prefix);
        xml.push_str("=\"");
        escape_xml(&mut xml, uri);
        xml.push('"');
    }
    xml.push_str(" lockId=\"");
    escape_xml(&mut xml, token);
    xml.push('"');
    if version == V110 {
        let count: usize = groups.iter().map(|g| g.features.len()).sum();
        write!(xml, " numberOfFeatures=\"{count}\"").expect("String write");
    }
    xml.push('>');

    if version == V110 {
        xml.push_str("<gml:featureMembers>");
    }
    for g in groups {
        for feature in &g.features {
            xml.push_str(&encode_gml_feature(&g.feature, &g.schema, feature)?);
            if xml.len() > limit {
                return Err(WfsError::OutputLimit);
            }
        }
    }
    if version == V110 {
        xml.push_str("</gml:featureMembers>");
    }
    xml.push_str("</wfs:FeatureCollection>");
    Ok(FeatureResponse {
        content_type: "text/xml",
        body: bounded(xml, limit)?,
    })
}

pub(super) fn feature_operations(xml: &mut String, version: Version, profile: WfsOperationProfile) {
    xml.push_str("<wfs:Operations>");
    let mut operations = vec!["Query"];
    if profile.transactional {
        operations.extend(["Insert", "Update", "Delete"]);
    }
    if profile.locking {
        operations.push("Lock");
    }
    for op in operations {
        if version == V100 {
            write!(xml, "<wfs:{op}/>").expect("String write");
        } else {
            write!(xml, "<wfs:Operation>{op}</wfs:Operation>").expect("String write");
        }
    }
    xml.push_str("</wfs:Operations>");
}

pub(super) fn validate_locked_format(
    value: Option<&str>,
    version: Version,
) -> Result<(), WfsError> {
    let Some(value) = value else {
        return Ok(());
    };
    let value = value.to_ascii_lowercase();
    let valid = if version == V100 {
        matches!(value.as_str(), "gml2" | "text/xml; subtype=gml/2.1.2")
    } else if version == V110 {
        matches!(value.as_str(), "gml3" | "text/xml; subtype=gml/3.1.1")
    } else {
        matches!(
            value.as_str(),
            "application/gml+xml" | "application/gml+xml; version=3.2" | "gml3"
        )
    };
    valid
        .then_some(())
        .ok_or(WfsError::InvalidParameter("OUTPUTFORMAT"))
}

// GeoServer1.1 emits the historical strict EPSG URN. Normalize this legacy GML
// spelling and decode its authority axes before the shared XY geometry parser.
fn normalize_geometry_nodes(
    node: &mut TransactionXmlNode,
    mut axis: bool,
    mut crs: Option<tastegeo_crs::CrsId>,
    inside: bool,
) -> Result<(), WfsError> {
    let geometry = matches!(
        node.name.as_str(),
        "Point"
            | "LineString"
            | "LinearRing"
            | "Polygon"
            | "MultiPoint"
            | "MultiLineString"
            | "MultiPolygon"
            | "MultiSurface"
            | "MultiCurve"
            | "GeometryCollection"
            | "MultiGeometry"
            | "Envelope"
            | "Box"
    );
    if geometry && let Some(name) = node.attributes.get_mut("srsName") {
        let lower = name.to_ascii_lowercase();
        let strict = lower
            .strip_prefix("urn:x-ogc:def:crs:epsg:")
            .or_else(|| lower.strip_prefix("urn:ogc:def:crs:epsg::"))
            .or_else(|| lower.strip_prefix("http://www.opengis.net/def/crs/epsg/0/"));
        let parsed = if let Some(code) = strict {
            let code = code
                .parse::<u32>()
                .ok()
                .filter(|code| *code > 0)
                .ok_or(WfsError::InvalidQuery)?;
            tastegeo_crs::CrsId::Epsg(code)
        } else {
            name.parse().map_err(|_| WfsError::InvalidQuery)?
        };
        if inside && crs != Some(parsed) {
            return Err(WfsError::InvalidQuery);
        }
        axis =
            strict.is_some() && parsed.authority_axis_order() == tastegeo_crs::AxisOrder::NorthEast;
        crs = Some(parsed);
        *name = parsed.canonical();
    }
    if axis {
        if node
            .attributes
            .get("srsDimension")
            .is_some_and(|v| v != "2")
        {
            return Err(WfsError::InvalidQuery);
        }
        if matches!(
            node.name.as_str(),
            "pos" | "posList" | "lowerCorner" | "upperCorner"
        ) {
            let mut values = node
                .text
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>();
            if values.is_empty() || values.len() % 2 != 0 {
                return Err(WfsError::InvalidQuery);
            }
            for pair in values.as_chunks_mut::<2>().0 {
                pair.swap(0, 1);
            }
            node.text = values.join(" ");
        } else if node.name == "coordinates" {
            if node.attributes.iter().any(|(k, v)| {
                !matches!(
                    (k.as_str(), v.as_str()),
                    ("decimal", ".") | ("cs", ",") | ("ts", " ")
                )
            }) {
                return Err(WfsError::InvalidQuery);
            }
            let mut tuples = Vec::new();
            for tuple in node.text.split_whitespace() {
                let parts = tuple.split(',').collect::<Vec<_>>();
                if parts.len() != 2 {
                    return Err(WfsError::InvalidQuery);
                }
                tuples.push(format!("{},{}", parts[1], parts[0]));
            }
            if tuples.is_empty() {
                return Err(WfsError::InvalidQuery);
            }
            node.text = tuples.join(" ");
        }
    }
    for child in &mut node.children {
        normalize_geometry_nodes(child, axis, crs, inside || geometry)?;
    }
    Ok(())
}

pub(super) fn output_geometry(
    geometry: &tastegeo_geometry::Geometry,
    version: Version,
    crs: Option<tastegeo_crs::CrsId>,
) -> std::borrow::Cow<'_, tastegeo_geometry::Geometry> {
    if version == V110
        && crs.is_some_and(|c| c.authority_axis_order() == tastegeo_crs::AxisOrder::NorthEast)
    {
        let mut geometry = geometry.clone();
        swap_geometry(&mut geometry);
        std::borrow::Cow::Owned(geometry)
    } else {
        std::borrow::Cow::Borrowed(geometry)
    }
}

fn swap_coordinate(p: &mut tastegeo_geometry::Coordinate) {
    std::mem::swap(&mut p.x, &mut p.y);
}
fn swap_geometry(geometry: &mut tastegeo_geometry::Geometry) {
    use tastegeo_geometry::Geometry as G;
    match geometry {
        G::Point(point) => {
            if let Some(point) = point {
                swap_coordinate(point);
            }
        }
        G::LineString(points) => {
            for point in points {
                swap_coordinate(point);
            }
        }
        G::Polygon(lines) | G::MultiLineString(lines) => {
            for point in lines.iter_mut().flatten() {
                swap_coordinate(point);
            }
        }
        G::MultiPoint(points) => {
            for point in points.iter_mut().flatten() {
                swap_coordinate(point);
            }
        }
        G::MultiPolygon(polygons) => {
            for point in polygons.iter_mut().flatten().flatten() {
                swap_coordinate(point);
            }
        }
        G::GeometryCollection(geometries) => {
            for geometry in geometries {
                swap_geometry(geometry);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_urn_axes_decode_once_and_output_does_not_mutate_stored_geometry() {
        for name in ["urn:x-ogc:def:crs:EPSG:4326", "urn:ogc:def:crs:EPSG::4326"] {
            let xml = format!("<Point srsName=\"{name}\"><pos>37 127</pos></Point>");
            let mut root =
                parse_transaction_xml_tree(xml.as_bytes(), TransactionXmlLimits::default())
                    .unwrap();
            normalize_geometry_nodes(&mut root, false, None, false).unwrap();
            assert_eq!(root.children[0].text, "127 37");
            assert_eq!(root.attributes["srsName"], "EPSG:4326");
        }
        let geometry = tastegeo_geometry::Geometry::Point(Some(tastegeo_geometry::Coordinate::xy(
            127.0, 37.0,
        )));
        let output = output_geometry(&geometry, V110, Some(tastegeo_crs::CrsId::Epsg(4326)));
        assert_eq!(
            *output,
            tastegeo_geometry::Geometry::Point(Some(tastegeo_geometry::Coordinate::xy(
                37.0, 127.0
            )))
        );
        assert_eq!(
            geometry,
            tastegeo_geometry::Geometry::Point(Some(tastegeo_geometry::Coordinate::xy(
                127.0, 37.0
            )))
        );
        assert_eq!(
            *output_geometry(&geometry, V200, Some(tastegeo_crs::CrsId::Epsg(4326))),
            geometry
        );
    }
}
