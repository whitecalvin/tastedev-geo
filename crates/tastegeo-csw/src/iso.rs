//! Records as ISO 19139 (`gmd:MD_Metadata`) documents.
//!
//! The catalog keeps no dates, contacts or languages. The schema asks for them, and lets a record
//! say that a value is not known (`gco:nilReason`), so that is what these records do.

use std::fmt::Write as _;

use crate::{Record, escape};

pub(crate) const NAMESPACE: &str = "http://www.isotc211.org/2005/gmd";
pub(crate) const SCHEMA: &str = "http://schemas.opengis.net/iso/19139/20060504/gmd/gmd.xsd";
const CODES: &str = "http://www.isotc211.org/2005/resources/codeList.xml";

fn text(xml: &mut String, name: &str, value: &str) {
    let _ = write!(
        xml,
        "<gmd:{name}><gco:CharacterString>{}</gco:CharacterString></gmd:{name}>",
        escape(value)
    );
}

pub(crate) fn write_record(xml: &mut String, record: &Record) {
    let _ = write!(
        xml,
        "<gmd:MD_Metadata xmlns:gmd=\"{NAMESPACE}\" xmlns:gco=\"http://www.isotc211.org/2005/gco\" xsi:schemaLocation=\"{NAMESPACE} {SCHEMA}\">"
    );
    text(xml, "fileIdentifier", &record.id);
    let _ = write!(
        xml,
        "<gmd:characterSet><gmd:MD_CharacterSetCode codeList=\"{CODES}#MD_CharacterSetCode\" codeListValue=\"utf8\">utf8</gmd:MD_CharacterSetCode></gmd:characterSet><gmd:hierarchyLevel><gmd:MD_ScopeCode codeList=\"{CODES}#MD_ScopeCode\" codeListValue=\"dataset\">dataset</gmd:MD_ScopeCode></gmd:hierarchyLevel><gmd:contact gco:nilReason=\"unknown\"/><gmd:dateStamp gco:nilReason=\"unknown\"/>"
    );
    text(
        xml,
        "metadataStandardName",
        "ISO 19115:2003 Geographic information - Metadata",
    );
    text(xml, "metadataStandardVersion", "ISO 19139:2007");
    xml.push_str(
        "<gmd:identificationInfo><gmd:MD_DataIdentification><gmd:citation><gmd:CI_Citation>",
    );
    text(xml, "title", &record.title);
    xml.push_str("<gmd:date gco:nilReason=\"unknown\"/></gmd:CI_Citation></gmd:citation>");
    match &record.abstract_text {
        Some(value) => text(xml, "abstract", value),
        None => xml.push_str("<gmd:abstract gco:nilReason=\"missing\"/>"),
    }
    if !record.subjects.is_empty() {
        xml.push_str("<gmd:descriptiveKeywords><gmd:MD_Keywords>");
        for subject in &record.subjects {
            text(xml, "keyword", subject);
        }
        xml.push_str("</gmd:MD_Keywords></gmd:descriptiveKeywords>");
    }
    xml.push_str("<gmd:language gco:nilReason=\"unknown\"/>");
    if let Some([west, south, east, north]) = record.bounds {
        xml.push_str(
            "<gmd:extent><gmd:EX_Extent><gmd:geographicElement><gmd:EX_GeographicBoundingBox>",
        );
        for (name, value) in [
            ("westBoundLongitude", west),
            ("eastBoundLongitude", east),
            ("southBoundLatitude", south),
            ("northBoundLatitude", north),
        ] {
            let _ = write!(
                xml,
                "<gmd:{name}><gco:Decimal>{value}</gco:Decimal></gmd:{name}>"
            );
        }
        xml.push_str(
            "</gmd:EX_GeographicBoundingBox></gmd:geographicElement></gmd:EX_Extent></gmd:extent>",
        );
    }
    xml.push_str("</gmd:MD_DataIdentification></gmd:identificationInfo>");
    if !record.references.is_empty() {
        xml.push_str("<gmd:distributionInfo><gmd:MD_Distribution><gmd:transferOptions><gmd:MD_DigitalTransferOptions>");
        for (scheme, url) in &record.references {
            let _ = write!(
                xml,
                "<gmd:onLine><gmd:CI_OnlineResource><gmd:linkage><gmd:URL>{}</gmd:URL></gmd:linkage>",
                escape(url)
            );
            text(xml, "protocol", scheme);
            // Clients add the layer of this name from the service at the address.
            if scheme.starts_with("OGC:") {
                text(xml, "name", &record.id);
            }
            xml.push_str("</gmd:CI_OnlineResource></gmd:onLine>");
        }
        xml.push_str("</gmd:MD_DigitalTransferOptions></gmd:transferOptions></gmd:MD_Distribution></gmd:distributionInfo>");
    }
    xml.push_str("</gmd:MD_Metadata>");
}
