use super::{OgcException, OwsServiceResponse, StatusCode};

// This runs only after the datastore executor has failed and rolled back. Parsing,
// authentication and token-owner checks retain their own failure boundary.
pub(super) fn failed_transaction(
    version: tastegeo_ogc_common::Version,
    error: &tastegeo_wfs::WfsError,
    handle: Option<&str>,
    limit: usize,
) -> Result<OwsServiceResponse, OgcException> {
    if version.major != 1 || !matches!(version.minor, 0 | 1) || version.patch != 0 {
        return Err(OgcException {
            code: "OperationNotSupported",
            locator: None,
            message: "Not a legacy transaction profile".to_owned(),
        });
    }
    let mut xml = if version.minor == 0 {
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wfs:WFS_TransactionResponse xmlns:wfs=\"http://www.opengis.net/wfs\" xmlns:ogc=\"http://www.opengis.net/ogc\" version=\"1.0.0\"><wfs:InsertResult><ogc:FeatureId fid=\"none\"/></wfs:InsertResult><wfs:TransactionResult><wfs:Status><wfs:FAILED/></wfs:Status><wfs:Message>Transaction execution failed</wfs:Message></wfs:TransactionResult></wfs:WFS_TransactionResponse>".to_owned()
    } else {
        OgcException {
            code: "InvalidParameterValue",
            locator: None,
            message: error.to_string(),
        }
        .to_xml()
    };
    if version.minor == 0
        && let Some(handle) = handle
    {
        let handle = super::xml_text_escape(handle)
            .replace('\r', "&#13;")
            .replace('\n', "&#10;")
            .replace('\t', "&#9;");
        xml = xml.replace(
            "<wfs:TransactionResult>",
            &format!("<wfs:TransactionResult handle=\"{handle}\">"),
        );
    }
    if xml.len() > limit {
        return Err(OgcException {
            code: "OperationProcessingFailed",
            locator: None,
            message: "Transaction response exceeds the output limit".to_owned(),
        });
    }
    Ok(OwsServiceResponse {
        status: StatusCode::OK,
        content_type: "text/xml;charset=UTF-8",
        body: xml.into_bytes(),
        stream: None,
        cancellation: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_legacy_transaction_preserves_escaped_root_handle() {
        let version = tastegeo_ogc_common::Version {
            major: 1,
            minor: 0,
            patch: 0,
        };
        let response = failed_transaction(
            version,
            &tastegeo_wfs::WfsError::InvalidQuery,
            Some("whole & \"quoted\"\r\n\t"),
            4096,
        )
        .unwrap();
        let body = String::from_utf8(response.body).unwrap();
        assert!(body.contains("handle=\"whole &amp; &quot;quoted&quot;&#13;&#10;&#9;\""));
        assert!(body.contains("<wfs:FAILED/>"));
        assert!(!body.contains("<wfs:SUCCESS/>"));
    }

    #[test]
    fn legacy_failed_transactions_never_encode_success_and_respect_output_limit() {
        for minor in [0, 1] {
            let version = tastegeo_ogc_common::Version {
                major: 1,
                minor,
                patch: 0,
            };
            let response =
                failed_transaction(version, &tastegeo_wfs::WfsError::InvalidQuery, None, 4096)
                    .unwrap();
            let body = String::from_utf8(response.body).unwrap();
            assert!(!body.contains("SUCCESS"));
            assert!(body.contains(if minor == 0 {
                "<wfs:FAILED/>"
            } else {
                "exceptionCode=\"InvalidParameterValue\""
            }));
            assert!(
                failed_transaction(version, &tastegeo_wfs::WfsError::InvalidQuery, None, 8)
                    .is_err()
            );
        }
        assert!(
            failed_transaction(
                tastegeo_ogc_common::Version {
                    major: 2,
                    minor: 0,
                    patch: 0
                },
                &tastegeo_wfs::WfsError::InvalidQuery,
                None,
                4096
            )
            .is_err()
        );
    }
}
