//! The layers and styles of an SLD document sent with a map request (`SLD_BODY`).

use super::{ParseLimits, StyleError, local_name};
use quick_xml::{Reader, events::Event};

/// One `NamedLayer` of the document, with its styles in document order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RequestLayer {
    pub name: String,
    pub styles: Vec<RequestStyle>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RequestStyle {
    pub name: String,
    /// The SLD document of a `UserStyle` alone; `None` for a `NamedStyle` of the catalog.
    pub source: Option<String>,
}

/// Reads which layers and styles the document names. The styles themselves are checked by
/// [`super::parse_sld`] when they are drawn.
///
/// # Errors
///
/// Returns a limit error, or an error for a document that is not well-formed XML.
pub fn request_layers(input: &str, limits: ParseLimits) -> Result<Vec<RequestLayer>, StyleError> {
    if input.len() > limits.max_document_bytes {
        return Err(StyleError::DocumentLimit);
    }
    let invalid = |error: &dyn std::fmt::Display| StyleError::InvalidXml(error.to_string());
    let mut reader = Reader::from_str(input);
    let mut path = Vec::<String>::new();
    let mut layers = Vec::<RequestLayer>::new();
    let mut root = (0, 0, String::new());
    let mut style_start = 0;
    loop {
        let start = position(&reader);
        match reader.read_event().map_err(|error| invalid(&error))? {
            Event::DocType(_) => return Err(StyleError::ForbiddenXml),
            Event::Start(event) => {
                let name = local_name(event.name().as_ref());
                match (path.len(), name.as_str()) {
                    (0, _) => {
                        let tag = String::from_utf8_lossy(event.name().as_ref()).into_owned();
                        root = (start, position(&reader), tag);
                    }
                    (1, "NamedLayer") => layers.push(RequestLayer::default()),
                    (2, "UserStyle" | "NamedStyle") if path[1] == "NamedLayer" => {
                        style_start = start;
                        if let Some(layer) = layers.last_mut() {
                            layer.styles.push(RequestStyle::default());
                        }
                    }
                    _ => {}
                }
                path.push(name);
                if path.len() > limits.max_depth {
                    return Err(StyleError::StructuralLimit);
                }
            }
            Event::Text(text) => {
                let text = text.decode().map_err(|error| invalid(&error))?;
                let path = path.iter().map(String::as_str).collect::<Vec<_>>();
                let Some(layer) = layers.last_mut() else {
                    continue;
                };
                match path.as_slice() {
                    [_, "NamedLayer", "Name"] => layer.name.push_str(text.trim()),
                    [_, "NamedLayer", "UserStyle" | "NamedStyle", "Name"] => {
                        if let Some(style) = layer.styles.last_mut() {
                            style.name.push_str(text.trim());
                        }
                    }
                    _ => {}
                }
            }
            Event::End(_) => {
                if path.len() == 3
                    && path[1] == "NamedLayer"
                    && path[2] == "UserStyle"
                    && let Some(style) = layers.last_mut().and_then(|layer| layer.styles.last_mut())
                {
                    // The root element is kept for the namespaces it declares.
                    style.source = Some(format!(
                        "{}<NamedLayer>{}</NamedLayer></{}>",
                        &input[root.0..root.1],
                        &input[style_start..position(&reader)],
                        root.2,
                    ));
                }
                path.pop();
            }
            Event::Eof if path.is_empty() && !root.2.is_empty() => return Ok(layers),
            Event::Eof => return Err(invalid(&"the document ends early")),
            _ => {}
        }
    }
}

fn position(reader: &Reader<&[u8]>) -> usize {
    usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_layers_and_styles_of_a_request() {
        let style = |name: &str| {
            format!(
                "<s:UserStyle><s:Name>{name}</s:Name><s:FeatureTypeStyle><s:Rule><s:Name>r</s:Name><s:PointSymbolizer/></s:Rule></s:FeatureTypeStyle></s:UserStyle>"
            )
        };
        let layers = request_layers(
            &format!(
                "<?xml version=\"1.0\"?><s:StyledLayerDescriptor xmlns:s=\"http://www.opengis.net/sld\"><s:NamedLayer><s:Name> a:b </s:Name>{}{}</s:NamedLayer><s:NamedLayer><s:Name>c</s:Name><s:NamedStyle><s:Name>line</s:Name></s:NamedStyle></s:NamedLayer></s:StyledLayerDescriptor>",
                style("x"),
                style("y")
            ),
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(
            (layers[0].name.as_str(), layers[1].name.as_str()),
            ("a:b", "c")
        );
        assert_eq!(layers[0].styles[1].name, "y");
        assert_eq!(layers[1].styles[0].name, "line");
        assert_eq!(layers[1].styles[0].source, None);
        for style in &layers[0].styles {
            let source = style.source.as_ref().unwrap();
            let parsed = crate::parse_sld(source.as_bytes(), ParseLimits::default()).unwrap();
            assert_eq!(parsed.rules.len(), 1);
        }
    }

    #[test]
    fn rejects_what_is_not_a_whole_document() {
        for text in ["bad", "<a><b></a>", "<a>", "<!DOCTYPE a><a/>", ""] {
            assert!(
                request_layers(text, ParseLimits::default()).is_err(),
                "{text}"
            );
        }
    }
}
