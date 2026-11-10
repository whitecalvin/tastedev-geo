//! Feature collections for the `vec:` processes: read from the `GeoJSON` the server's own WFS
//! returns for a referenced layer, and written back as a `GeoJSON` `FeatureCollection`.
//!
//! Attribute types are inferred from the values: whole numbers → integer, other numbers →
//! double, true/false → boolean, anything else (or a mix) → text.

use std::collections::BTreeMap;

use serde_json::Value as Json;
use tastegeo_datastore_api::{
    AttributeDescriptor, AttributeWriteMode, DataType, Feature, FeatureType, Value,
};
use tastegeo_geometry::{Geometry, GeometryLimits};

/// The attribute the default geometry is kept under.
pub(crate) const GEOMETRY: &str = "geometry";

/// One layer's features with the schema the filters and outputs use.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub(crate) schema: FeatureType,
    pub(crate) features: Vec<Feature>,
}

impl Layer {
    /// A layer of bare geometries (no attributes).
    pub(crate) fn of_geometries(geometries: Vec<Geometry>) -> Self {
        Self {
            schema: schema(Vec::new()),
            features: geometries
                .into_iter()
                .enumerate()
                .map(|(index, geometry)| Feature {
                    id: format!("f.{index}"),
                    values: BTreeMap::from([(GEOMETRY.to_owned(), Value::Geometry(geometry))]),
                })
                .collect(),
        }
    }

    /// The default geometries, skipping features without one.
    pub(crate) fn geometries(&self) -> impl Iterator<Item = &Geometry> {
        self.features
            .iter()
            .filter_map(|feature| match feature.values.get(GEOMETRY) {
                Some(Value::Geometry(geometry)) => Some(geometry),
                _ => None,
            })
    }
}

fn schema(mut attributes: Vec<AttributeDescriptor>) -> FeatureType {
    attributes.insert(
        0,
        AttributeDescriptor {
            name: GEOMETRY.to_owned(),
            data_type: DataType::Geometry,
            nullable: true,
            write_mode: AttributeWriteMode::GeneratedAlways,
        },
    );
    FeatureType {
        name: "features".to_owned(),
        attributes,
        geometry_attribute: Some(GEOMETRY.to_owned()),
        crs: None,
    }
}

/// Reads a `GeoJSON` `FeatureCollection`.
///
/// # Errors
/// Returns a message for a document that is not a feature collection or holds a bad geometry.
pub(crate) fn from_geojson(bytes: &[u8], limits: GeometryLimits) -> Result<Layer, String> {
    let document: Json =
        serde_json::from_slice(bytes).map_err(|_| "the features are not GeoJSON".to_owned())?;
    let items = document
        .get("features")
        .and_then(Json::as_array)
        .ok_or_else(|| "the features are not a GeoJSON FeatureCollection".to_owned())?;
    // Attribute name → (all whole numbers, all numbers, all booleans, all strings) over non-null values.
    let mut kinds: BTreeMap<String, (bool, bool, bool, bool)> = BTreeMap::new();
    for item in items {
        if let Some(properties) = item.get("properties").and_then(Json::as_object) {
            for (name, value) in properties {
                let kind = kinds
                    .entry(name.clone())
                    .or_insert((true, true, true, true));
                if value.is_null() {
                    continue;
                }
                kind.0 &= value.is_i64() || value.is_u64();
                kind.1 &= value.is_number();
                kind.2 &= value.is_boolean();
                kind.3 &= value.is_string();
            }
        }
    }
    let types = kinds
        .into_iter()
        .filter(|(name, _)| name != GEOMETRY)
        .map(|(name, (whole, number, boolean, _))| {
            let data_type = if boolean {
                DataType::Boolean
            } else if whole && number {
                DataType::Int64
            } else if number {
                DataType::Float64
            } else {
                DataType::String
            };
            (name, data_type)
        })
        .collect::<Vec<_>>();
    let mut features = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let mut values = BTreeMap::new();
        match item.get("geometry") {
            None | Some(Json::Null) => {}
            Some(geometry) => {
                let bytes = serde_json::to_vec(geometry)
                    .map_err(|_| "a geometry could not be read".to_owned())?;
                let geometry = tastegeo_geometry::from_geojson_structure(&bytes, limits)
                    .map_err(|error| format!("a geometry could not be read: {error}"))?;
                values.insert(GEOMETRY.to_owned(), Value::Geometry(geometry));
            }
        }
        let properties = item.get("properties").and_then(Json::as_object);
        for (name, data_type) in &types {
            let value = properties
                .and_then(|properties| properties.get(name))
                .unwrap_or(&Json::Null);
            values.insert(name.clone(), attribute_value(value, *data_type));
        }
        let id = match item.get("id") {
            Some(Json::String(id)) => id.clone(),
            Some(Json::Number(id)) => id.to_string(),
            _ => format!("f.{index}"),
        };
        features.push(Feature { id, values });
    }
    let attributes = types
        .into_iter()
        .map(|(name, data_type)| AttributeDescriptor {
            name,
            data_type,
            nullable: true,
            write_mode: AttributeWriteMode::GeneratedAlways,
        })
        .collect();
    Ok(Layer {
        schema: schema(attributes),
        features,
    })
}

fn attribute_value(value: &Json, data_type: DataType) -> Value {
    match (value, data_type) {
        (Json::Null, _) => Value::Null,
        (Json::Bool(flag), DataType::Boolean) => Value::Boolean(*flag),
        (Json::Number(number), DataType::Int64) => {
            number.as_i64().map_or(Value::Null, Value::Int64)
        }
        (Json::Number(number), DataType::Float64) => {
            number.as_f64().map_or(Value::Null, Value::Float64)
        }
        (Json::String(text), _) => Value::String(text.clone()),
        (other, _) => Value::String(other.to_string()),
    }
}

fn json_value(value: &Value, limits: GeometryLimits) -> Result<Json, String> {
    Ok(match value {
        Value::Null | Value::Binary(_) => Json::Null,
        Value::Boolean(flag) => Json::Bool(*flag),
        Value::Int32(number) => Json::from(*number),
        Value::Int64(number) => Json::from(*number),
        Value::Float64(number) => {
            serde_json::Number::from_f64(*number).map_or(Json::Null, Json::Number)
        }
        Value::Decimal(number) => Json::Number(
            number
                .to_string()
                .parse()
                .map_err(|_| "invalid decimal".to_owned())?,
        ),
        Value::String(text) | Value::Date(text) | Value::DateTime(text) => {
            Json::String(text.clone())
        }
        Value::Geometry(geometry) => {
            let bytes = tastegeo_geometry::to_geojson(geometry, limits)
                .map_err(|error| format!("a geometry could not be written: {error}"))?;
            serde_json::from_slice(&bytes)
                .map_err(|_| "a geometry could not be written".to_owned())?
        }
    })
}

/// Writes the layer as a `GeoJSON` `FeatureCollection`.
///
/// # Errors
/// Returns a message when a geometry cannot be encoded.
pub(crate) fn to_geojson(layer: &Layer, limits: GeometryLimits) -> Result<String, String> {
    let features = layer
        .features
        .iter()
        .map(|feature| {
            let geometry = match feature.values.get(GEOMETRY) {
                Some(value) => json_value(value, limits)?,
                None => Json::Null,
            };
            let mut properties = serde_json::Map::new();
            for attribute in &layer.schema.attributes {
                if attribute.name == GEOMETRY {
                    continue;
                }
                let value = feature.values.get(&attribute.name).unwrap_or(&Value::Null);
                properties.insert(attribute.name.clone(), json_value(value, limits)?);
            }
            Ok(serde_json::json!({ "type": "Feature", "id": feature.id, "geometry": geometry, "properties": properties }))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(serde_json::json!({ "type": "FeatureCollection", "features": features }).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes_feature_collections_with_inferred_types() {
        let body = br#"{"type":"FeatureCollection","features":[
{"type":"Feature","id":"states.1","geometry":{"type":"Point","coordinates":[1,2]},"properties":{"name":"A","persons":10,"area":1.5,"big":true}},
{"type":"Feature","id":"states.2","geometry":null,"properties":{"name":null,"persons":3,"area":2,"big":false}}]}"#;
        let layer = from_geojson(body, GeometryLimits::default()).unwrap();
        let types = layer
            .schema
            .attributes
            .iter()
            .map(|one| (one.name.as_str(), one.data_type))
            .collect::<Vec<_>>();
        assert_eq!(
            types,
            [
                ("geometry", DataType::Geometry),
                ("area", DataType::Float64),
                ("big", DataType::Boolean),
                ("name", DataType::String),
                ("persons", DataType::Int64)
            ]
        );
        assert_eq!(layer.features[1].values["area"], Value::Float64(2.0));
        assert_eq!(layer.geometries().count(), 1);
        let written: Json =
            serde_json::from_str(&to_geojson(&layer, GeometryLimits::default()).unwrap()).unwrap();
        assert_eq!(written["features"][0]["id"], "states.1");
        assert_eq!(written["features"][0]["properties"]["persons"], 10);
        assert_eq!(written["features"][0]["geometry"]["type"], "Point");
        assert_eq!(written["features"][1]["geometry"], Json::Null);
        assert!(from_geojson(b"{}", GeometryLimits::default()).is_err());
    }
}
