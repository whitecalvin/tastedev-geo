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
    // The shared GML parser handles authority axes once, including legacy URNs.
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
    // The shared GML parser handles authority axes once, including legacy URNs.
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
        write!(xml,"<wfs:TransactionSummary><wfs:totalInserted>{}</wfs:totalInserted><wfs:totalUpdated>{}</wfs:totalUpdated><wfs:totalDeleted>{}</wfs:totalDeleted></wfs:TransactionSummary><wfs:InsertResults>",summary.inserted,summary.updated,summary.deleted).expect("String write");
    }
    // Both legacy schemas require the placeholder when there was no insertion.
    let mut ids = summary
        .inserted_ids
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>();
    if ids.is_empty() {
        ids.push("none");
    }
    for (index, id) in ids.into_iter().enumerate() {
        xml.push_str(if version == V100 {
            "<wfs:InsertResult"
        } else {
            "<wfs:Feature"
        });
        transaction_handles::write_attribute(&mut xml, summary.handles.insertion(index))?;
        xml.push_str("><ogc:FeatureId fid=\"");
        escape_xml(&mut xml, id);
        xml.push_str(if version == V100 {
            "\"/></wfs:InsertResult>"
        } else {
            "\"/></wfs:Feature>"
        });
    }
    if version == V100 {
        xml.push_str("<wfs:TransactionResult");
        transaction_handles::write_attribute(&mut xml, summary.handles.transaction.as_deref())?;
        xml.push_str("><wfs:Status><wfs:SUCCESS/></wfs:Status></wfs:TransactionResult>");
    } else {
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
        // Either part must hold a feature when it is written.
        if ids.is_empty() {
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
    version: Version,
    groups: &[GetFeatureWithLockSnapshotGroup],
    token: &str,
    limit: usize,
) -> Result<FeatureResponse, WfsError> {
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
    if version == V100 {
        // GML 2 requires the bounds of a collection.
        xml.push_str("<gml:boundedBy><gml:null>unknown</gml:null></gml:boundedBy>");
    }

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
