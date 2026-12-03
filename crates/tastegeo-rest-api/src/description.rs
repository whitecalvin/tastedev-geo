//! Title, abstract, keywords and bounds shared by feature types and coverages.
use std::fmt::Write as _;

use serde::Serialize;
use serde_json::Value;

use super::{BoundedXmlNode, ContractError, optional_child, required_leaf, xml_escape};

/// The elements a resource document may hold besides its identity.
pub(super) const ELEMENTS: [&str; 5] = [
    "title",
    "abstract",
    "keywords",
    "nativeBoundingBox",
    "latLonBoundingBox",
];

/// `None` is an absent element: an update keeps the current value.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ResourceDescription {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(rename = "abstract", skip_serializing_if = "Option::is_none")]
    pub abstract_text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keywords: Option<Keywords>,
    #[serde(rename = "nativeBoundingBox", skip_serializing_if = "Option::is_none")]
    pub native_bounds: Option<BoundingBox>,
    #[serde(rename = "latLonBoundingBox", skip_serializing_if = "Option::is_none")]
    pub geographic_bounds: Option<BoundingBox>,
    /// Only coverages have parameters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parameters: Option<CoverageParameters>,
}

/// The reader parameters the server acts on (`InputTransparentColor`, `OutputTransparentColor`);
/// the others a `GeoServer` document holds are ignored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CoverageParameters {
    entry: Vec<CoverageParameter>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct CoverageParameter {
    string: [String; 2],
}

impl CoverageParameters {
    #[must_use]
    pub fn with_transparent_color([red, green, blue]: [u8; 3]) -> Self {
        Self::of([(
            OUTPUT_COLOR.to_owned(),
            format!("#{red:02X}{green:02X}{blue:02X}"),
        )])
    }

    fn of(entries: impl IntoIterator<Item = (String, String)>) -> Self {
        Self {
            entry: entries
                .into_iter()
                .filter(|(key, value)| {
                    (key == OUTPUT_COLOR || key == "InputTransparentColor") && !value.is_empty()
                })
                .map(|(key, value)| CoverageParameter {
                    string: [key, value],
                })
                .collect(),
        }
    }

    /// The colour drawn as nothing: the output one, or else the input one a `GeoTIFF` has.
    #[must_use]
    pub fn transparent_color(&self) -> Option<&str> {
        self.entry
            .iter()
            .find(|one| one.string[0] == OUTPUT_COLOR)
            .or(self.entry.first())
            .map(|one| one.string[1].as_str())
    }
}

const OUTPUT_COLOR: &str = "OutputTransparentColor";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Keywords {
    pub string: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BoundingBox {
    pub minx: f64,
    pub maxx: f64,
    pub miny: f64,
    pub maxy: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crs: Option<String>,
}

impl BoundingBox {
    fn checked(self) -> Result<Self, ContractError> {
        let finite = [self.minx, self.maxx, self.miny, self.maxy]
            .iter()
            .all(|value| value.is_finite());
        if finite && self.minx <= self.maxx && self.miny <= self.maxy {
            Ok(self)
        } else {
            Err(ContractError::InvalidDocument)
        }
    }
}

const INVALID: ContractError = ContractError::InvalidDocument;

/// Reads the description from a `GeoServer` resource object (`featureType` or `coverage`).
pub(super) fn from_json(resource: &Value) -> Result<ResourceDescription, ContractError> {
    let text = |name: &str| match resource.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        Some(_) => Err(INVALID),
    };
    // `"keywords":""` is how `GeoServer` writes an empty list.
    let keywords = match resource.get("keywords") {
        None | Some(Value::Null) => None,
        Some(Value::String(value)) if value.is_empty() => Some(Keywords::default()),
        Some(value) => Some(match value.get("string") {
            Some(Value::String(one)) => Keywords {
                string: vec![one.clone()],
            },
            Some(Value::Array(many)) => Keywords {
                string: many
                    .iter()
                    .map(|one| one.as_str().map(str::to_owned).ok_or(INVALID))
                    .collect::<Result<_, _>>()?,
            },
            _ => return Err(INVALID),
        }),
    };
    let bounds = |name: &str| {
        let Some(value) = resource.get(name).filter(|value| !value.is_null()) else {
            return Ok(None);
        };
        let number = |key: &str| value.get(key).and_then(Value::as_f64).ok_or(INVALID);
        // A projected system is written as `{"@class":"projected","$":"EPSG:5186"}`.
        let crs = value
            .get("crs")
            .and_then(|crs| crs.as_str().or_else(|| crs.get("$")?.as_str()))
            .map(str::to_owned);
        let bounds = BoundingBox {
            minx: number("minx")?,
            maxx: number("maxx")?,
            miny: number("miny")?,
            maxy: number("maxy")?,
            crs,
        };
        // `GeoServer` writes 0..-1 for a layer without data.
        if bounds.minx > bounds.maxx || bounds.miny > bounds.maxy {
            return Ok(None);
        }
        bounds.checked().map(Some)
    };
    Ok(ResourceDescription {
        title: text("title")?,
        abstract_text: text("abstract")?,
        keywords,
        native_bounds: bounds("nativeBoundingBox")?,
        geographic_bounds: bounds("latLonBoundingBox")?,
        parameters: parameters_from_json(resource),
    })
}

fn parameters_from_json(resource: &Value) -> Option<CoverageParameters> {
    let entries = match resource.get("parameters")?.get("entry")? {
        Value::Array(many) => many.as_slice(),
        one => std::slice::from_ref(one),
    };
    Some(CoverageParameters::of(entries.iter().filter_map(|one| {
        let pair = one.get("string")?.as_array()?;
        Some((
            pair.first()?.as_str()?.to_owned(),
            pair.get(1)?.as_str()?.to_owned(),
        ))
    })))
}

pub(super) fn from_xml(root: &BoundedXmlNode) -> Result<ResourceDescription, ContractError> {
    let text = |name: &str| match optional_child(root, name)? {
        Some(node) if node.children.is_empty() => Ok(Some(node.text.clone())),
        Some(_) => Err(INVALID),
        None => Ok(None),
    };
    let keywords = optional_child(root, "keywords")?
        .map(|node| {
            node.children
                .iter()
                .map(|one| {
                    (one.name == "string" && one.children.is_empty())
                        .then(|| one.text.clone())
                        .ok_or(INVALID)
                })
                .collect::<Result<_, _>>()
                .map(|string| Keywords { string })
        })
        .transpose()?;
    let bounds = |name: &str| {
        optional_child(root, name)?
            .map(|node| {
                let number = |key: &str| required_leaf(node, key)?.parse().map_err(|_| INVALID);
                BoundingBox {
                    minx: number("minx")?,
                    maxx: number("maxx")?,
                    miny: number("miny")?,
                    maxy: number("maxy")?,
                    crs: optional_child(node, "crs")?.map(|crs| crs.text.clone()),
                }
                .checked()
            })
            .transpose()
    };
    Ok(ResourceDescription {
        title: text("title")?,
        abstract_text: text("abstract")?,
        keywords,
        native_bounds: bounds("nativeBoundingBox")?,
        geographic_bounds: bounds("latLonBoundingBox")?,
        parameters: optional_child(root, "parameters")?.map(|node| {
            CoverageParameters::of(node.children.iter().filter_map(|entry| {
                let [key, value] = entry.children.as_slice() else {
                    return None;
                };
                Some((key.text.clone(), value.text.clone()))
            }))
        }),
    })
}

pub(super) fn to_xml(description: &ResourceDescription) -> String {
    let mut xml = String::new();
    for (name, value) in [
        ("title", &description.title),
        ("abstract", &description.abstract_text),
    ] {
        if let Some(value) = value {
            let _ = write!(xml, "<{name}>{}</{name}>", xml_escape(value));
        }
    }
    if let Some(keywords) = &description.keywords {
        xml.push_str("<keywords>");
        for keyword in &keywords.string {
            let _ = write!(xml, "<string>{}</string>", xml_escape(keyword));
        }
        xml.push_str("</keywords>");
    }
    for (name, bounds) in [
        ("nativeBoundingBox", &description.native_bounds),
        ("latLonBoundingBox", &description.geographic_bounds),
    ] {
        if let Some(bounds) = bounds {
            let _ = write!(
                xml,
                "<{name}><minx>{}</minx><maxx>{}</maxx><miny>{}</miny><maxy>{}</maxy>",
                bounds.minx, bounds.maxx, bounds.miny, bounds.maxy
            );
            if let Some(crs) = &bounds.crs {
                let _ = write!(xml, "<crs>{}</crs>", xml_escape(crs));
            }
            let _ = write!(xml, "</{name}>");
        }
    }
    if let Some(parameters) = &description.parameters {
        xml.push_str("<parameters>");
        for CoverageParameter {
            string: [key, value],
        } in &parameters.entry
        {
            let _ = write!(
                xml,
                "<entry><string>{key}</string><string>{}</string></entry>",
                xml_escape(value)
            );
        }
        xml.push_str("</parameters>");
    }
    xml
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_geoserver_documents_and_writes_them_back() {
        let resource = serde_json::json!({
            "title": "Spearfish roads", "abstract": "", "keywords": {"string": ["roads", "sf"]},
            "nativeBoundingBox": {"minx": 1.5, "maxx": 2, "miny": -3, "maxy": 4,
                "crs": {"@class": "projected", "$": "EPSG:26713"}},
            "latLonBoundingBox": {"minx": 0, "maxx": -1, "miny": 0, "maxy": -1, "crs": "EPSG:4326"},
            "parameters": {"entry": [{"string": "Filter", "null": ""},
                {"string": ["AllowMultithreading", false]}, {"string": ["OutputTransparentColor", ""]},
                {"string": ["InputTransparentColor", "#000000"]}]}
        });
        let parsed = from_json(&resource).unwrap();
        assert_eq!(parsed.title.as_deref(), Some("Spearfish roads"));
        assert_eq!(parsed.abstract_text.as_deref(), Some(""));
        assert_eq!(parsed.keywords.as_ref().unwrap().string, ["roads", "sf"]);
        let native = parsed.native_bounds.as_ref().unwrap();
        assert_eq!(native.crs.as_deref(), Some("EPSG:26713"));
        assert_eq!(parsed.geographic_bounds, None, "a layer without data");
        let parameters = parsed.parameters.as_ref().unwrap();
        assert_eq!(parameters.transparent_color(), Some("#000000"));
        let xml = format!("<coverage>{}</coverage>", to_xml(&parsed));
        let root = super::super::parse_bounded_xml_tree(xml.as_bytes(), 4096, 4, 40).unwrap();
        assert_eq!(from_xml(&root).unwrap(), parsed);
        assert_eq!(
            from_json(&serde_json::to_value(&parsed).unwrap()).unwrap(),
            parsed
        );
        for wrong in [
            serde_json::json!({"title": 1}),
            serde_json::json!({"keywords": {"string": [1]}}),
            serde_json::json!({"latLonBoundingBox": {"minx": 1}}),
        ] {
            assert_eq!(from_json(&wrong), Err(INVALID), "{wrong}");
        }
    }
}
