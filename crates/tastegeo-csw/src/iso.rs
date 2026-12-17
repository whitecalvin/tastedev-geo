//! Records as ISO 19139 (`gmd:MD_Metadata`) documents.
//!
//! The schema asks for values the catalog may not hold, such as the date of the data, its language
//! or a contact, and lets a record say that a value is not known (`gco:nilReason`).

use std::fmt::Write as _;

use tastegeo_ogc_common::ServiceProvider;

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

/// Elements of text inside `around`, outermost first, or nothing without any text.
fn texts(xml: &mut String, around: [&str; 2], values: &[(&str, &str)]) {
    if values.iter().all(|(_, value)| value.is_empty()) {
        return;
    }
    let _ = write!(xml, "<gmd:{}><gmd:{}>", around[0], around[1]);
    for (name, value) in values.iter().filter(|(_, value)| !value.is_empty()) {
        text(xml, name, value);
    }
    let _ = write!(xml, "</gmd:{}></gmd:{}>", around[1], around[0]);
}

fn write_contact(xml: &mut String, element: &str, contact: &ServiceProvider) {
    let _ = write!(xml, "<gmd:{element}><gmd:CI_ResponsibleParty>");
    for (name, value) in [
        ("individualName", &contact.individual_name),
        ("organisationName", &contact.name),
        ("positionName", &contact.position_name),
    ] {
        if !value.is_empty() {
            text(xml, name, value);
        }
    }
    let mut info = String::new();
    texts(
        &mut info,
        ["phone", "CI_Telephone"],
        &[("voice", &contact.voice), ("facsimile", &contact.facsimile)],
    );
    texts(
        &mut info,
        ["address", "CI_Address"],
        &[
            ("deliveryPoint", &contact.delivery_point),
            ("city", &contact.city),
            ("administrativeArea", &contact.administrative_area),
            ("postalCode", &contact.postal_code),
            ("country", &contact.country),
            ("electronicMailAddress", &contact.email),
        ],
    );
    if !info.is_empty() {
        let _ = write!(
            xml,
            "<gmd:contactInfo><gmd:CI_Contact>{info}</gmd:CI_Contact></gmd:contactInfo>"
        );
    }
    let _ = write!(
        xml,
        "<gmd:role><gmd:CI_RoleCode codeList=\"{CODES}#CI_RoleCode\" codeListValue=\"pointOfContact\">pointOfContact</gmd:CI_RoleCode></gmd:role></gmd:CI_ResponsibleParty></gmd:{element}>"
    );
}

/// The creation and revision dates of the citation, or that they are not known.
fn write_dates(xml: &mut String, record: &Record) {
    let dates = [
        ("creation", &record.created),
        ("revision", &record.modified),
    ];
    if dates.iter().all(|(_, time)| time.is_none()) {
        xml.push_str("<gmd:date gco:nilReason=\"unknown\"/>");
    }
    for (kind, time) in dates {
        if let Some(time) = time {
            let _ = write!(
                xml,
                "<gmd:date><gmd:CI_Date><gmd:date><gco:DateTime>{}</gco:DateTime></gmd:date><gmd:dateType><gmd:CI_DateTypeCode codeList=\"{CODES}#CI_DateTypeCode\" codeListValue=\"{kind}\">{kind}</gmd:CI_DateTypeCode></gmd:dateType></gmd:CI_Date></gmd:date>",
                escape(time)
            );
        }
    }
}

pub(crate) fn write_record(xml: &mut String, record: &Record) {
    let _ = write!(
        xml,
        "<gmd:MD_Metadata xmlns:gmd=\"{NAMESPACE}\" xmlns:gco=\"http://www.isotc211.org/2005/gco\" xsi:schemaLocation=\"{NAMESPACE} {SCHEMA}\">"
    );
    text(xml, "fileIdentifier", &record.id);
    let _ = write!(
        xml,
        "<gmd:characterSet><gmd:MD_CharacterSetCode codeList=\"{CODES}#MD_CharacterSetCode\" codeListValue=\"utf8\">utf8</gmd:MD_CharacterSetCode></gmd:characterSet><gmd:hierarchyLevel><gmd:MD_ScopeCode codeList=\"{CODES}#MD_ScopeCode\" codeListValue=\"dataset\">dataset</gmd:MD_ScopeCode></gmd:hierarchyLevel>"
    );
    match &record.contact {
        Some(contact) => write_contact(xml, "contact", contact),
        None => xml.push_str("<gmd:contact gco:nilReason=\"unknown\"/>"),
    }
    match &record.modified {
        Some(time) => {
            let _ = write!(
                xml,
                "<gmd:dateStamp><gco:DateTime>{}</gco:DateTime></gmd:dateStamp>",
                escape(time)
            );
        }
        None => xml.push_str("<gmd:dateStamp gco:nilReason=\"unknown\"/>"),
    }
    text(
        xml,
        "metadataStandardName",
        "ISO 19115:2003 Geographic information - Metadata",
    );
    text(xml, "metadataStandardVersion", "ISO 19139:2007");
    if let Some(crs) = &record.crs {
        xml.push_str("<gmd:referenceSystemInfo><gmd:MD_ReferenceSystem><gmd:referenceSystemIdentifier><gmd:RS_Identifier>");
        match crs.split_once(':') {
            Some((space, code)) => {
                text(xml, "code", code);
                text(xml, "codeSpace", space);
            }
            None => text(xml, "code", crs),
        }
        xml.push_str("</gmd:RS_Identifier></gmd:referenceSystemIdentifier></gmd:MD_ReferenceSystem></gmd:referenceSystemInfo>");
    }
    xml.push_str(
        "<gmd:identificationInfo><gmd:MD_DataIdentification><gmd:citation><gmd:CI_Citation>",
    );
    text(xml, "title", &record.title);
    write_dates(xml, record);
    xml.push_str("</gmd:CI_Citation></gmd:citation>");
    match &record.abstract_text {
        Some(value) => text(xml, "abstract", value),
        None => xml.push_str("<gmd:abstract gco:nilReason=\"missing\"/>"),
    }
    if let Some(contact) = &record.contact {
        write_contact(xml, "pointOfContact", contact);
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
