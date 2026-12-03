//! Bounds and default styles of newly published layers: a document (or an uploaded file) that
//! names neither still gives a layer clients can zoom to and draw.

use std::collections::BTreeSet;
use std::time::Duration;

use futures_util::TryStreamExt as _;
use tastegeo_catalog::{Catalog, CatalogBounds, ResourceKind};
use tastegeo_crs::CrsId;
use tastegeo_datastore_api::{QueryContext, SchemaTypeHint, Value, VectorStore};
use tastegeo_geometry::{Envelope, Geometry};

/// Reading the extent of one resource may take this long; it stays unset after that.
const EXTENT_TIMEOUT: Duration = Duration::from_mins(1);

/// What the data of one resource says about it.
#[derive(Default)]
struct Measured {
    native: Option<CatalogBounds>,
    geographic: Option<CatalogBounds>,
    /// The style name of the geometry kind, and whether every feature is of that kind.
    style: Option<(&'static str, bool)>,
}

/// Fills the missing bounds and default styles of the resources that `before` does not have.
pub(super) async fn complete(catalog: &mut Catalog, before: &Catalog) {
    let added = catalog
        .resources
        .keys()
        .filter(|key| !before.resources.contains_key(*key))
        .cloned()
        .collect::<Vec<_>>();
    if added.is_empty() {
        return;
    }
    let measured = measure(catalog, &added).await;
    for (key, measured) in measured {
        if measured.native.is_some() || measured.geographic.is_some() {
            let title = key.split_once(':').map_or(key.as_str(), |(_, name)| name);
            let metadata = catalog
                .resource_metadata
                .entry(key.clone())
                .or_insert_with(|| tastegeo_catalog::ResourceMetadata {
                    title: title.to_owned(),
                    ..tastegeo_catalog::ResourceMetadata::default()
                });
            metadata.native_bounds = metadata.native_bounds.take().or(measured.native);
            metadata.geographic_bounds = metadata.geographic_bounds.take().or(measured.geographic);
        }
        let Some(style) = measured.style else {
            continue;
        };
        let unstyled = catalog
            .layers
            .values()
            .filter(|layer| layer.resource == key && layer.default_style.is_none())
            .map(|layer| layer.name.clone())
            .collect::<Vec<_>>();
        if unstyled.is_empty() {
            continue;
        }
        let style = default_style(catalog, &key, style);
        for name in unstyled {
            if let Some(layer) = catalog.layers.get_mut(&name) {
                layer.default_style = Some(style.clone());
            }
        }
    }
}

/// `?recalculate=nativebbox,latlonbbox` of an update: puts the extents read from the data into
/// the document. `srs` is the CRS the same document declares.
pub(super) async fn recalculate(
    runtime: &super::ReloadableOwsHandler,
    key: &str,
    query: Option<&str>,
    srs: Option<&str>,
    description: &mut tastegeo_rest_api::ResourceDescription,
) -> Result<(), &'static str> {
    let wanted = form_urlencoded::parse(query.unwrap_or_default().as_bytes())
        .find(|(name, _)| name == "recalculate")
        .map(|(_, value)| value.into_owned())
        .unwrap_or_default();
    let (mut native, mut geographic) = (false, false);
    for part in wanted.split(',').filter(|part| !part.is_empty()) {
        match part {
            "nativebbox" => native = true,
            "latlonbbox" => geographic = true,
            _ => return Err("recalculate takes nativebbox and latlonbbox"),
        }
    }
    let Some((_, catalog)) = runtime
        .catalog_snapshot()
        .filter(|(_, catalog)| (native || geographic) && catalog.resources.contains_key(key))
    else {
        return Ok(());
    };
    let mut catalog = catalog.as_ref().clone();
    if let (Some(srs), Some(resource)) = (srs, catalog.resources.get_mut(key)) {
        resource.native_crs = Some(srs.to_owned());
    }
    let measured = measure(&catalog, &[key.to_owned()]).await.pop();
    let Some((
        _,
        Measured {
            native: Some(native_bounds),
            geographic: Some(geographic_bounds),
            ..
        },
    )) = measured
    else {
        return Err("the bounds could not be read from the data");
    };
    if native {
        description.native_bounds = super::rest_bounds(&native_bounds);
    }
    if geographic {
        description.geographic_bounds = super::rest_bounds(&geographic_bounds);
    }
    Ok(())
}

/// Reads the extents and geometry kinds of resources from their stores.
async fn measure(catalog: &Catalog, keys: &[String]) -> Vec<(String, Measured)> {
    let mut wanted = catalog.clone();
    wanted.resources.retain(|key, _| keys.contains(key));
    let stores = wanted
        .resources
        .values()
        .map(|resource| resource.store.clone())
        .collect::<BTreeSet<_>>();
    wanted.stores.retain(|name, _| stores.contains(name));
    wanted
        .file_store_options
        .retain(|name, _| stores.contains(name));
    wanted.resource_metadata.retain(|key, _| keys.contains(key));
    wanted.layers.clear();
    wanted.layer_styles.clear();
    wanted.layer_groups.clear();
    let Ok(assembly) = super::assemble_vector_stores(&wanted).await else {
        return Vec::new();
    };
    let context = QueryContext::new("layer-bounds", u64::from(u32::MAX));
    let mut out = Vec::new();
    for (key, resource) in &wanted.resources {
        let reading = async {
            if resource.kind == ResourceKind::Coverage {
                let store = assembly.raster_stores.get(&resource.store)?;
                let schema = store.coverage_schema(&context, &resource.name).await.ok()?;
                return Some((
                    Some(schema.envelope),
                    Some(schema.crs),
                    Some(("raster", true)),
                ));
            }
            let store = assembly.vector_stores.get(&resource.store)?;
            let schema = store.schema(&context, &resource.name).await.ok()?;
            let crs = schema.crs.or_else(|| {
                let declared = resource.native_crs.as_deref()?;
                declared.parse().ok()
            });
            schema.geometry_attribute.as_ref()?;
            let style = geometry_style(store.as_ref(), &context, &schema).await;
            let extent = store
                .native_extent(&context, &resource.name)
                .await
                .ok()
                .flatten();
            Some((extent, crs, style))
        };
        let Ok(Some((extent, crs, style))) = tokio::time::timeout(EXTENT_TIMEOUT, reading).await
        else {
            continue;
        };
        let (native, geographic) = match (extent, crs) {
            (Some(extent), Some(crs)) => (
                bounds(extent, crs),
                tastegeo_wms::transform_query_envelope(extent, crs, CrsId::Epsg(4326))
                    .ok()
                    .and_then(|extent| bounds(extent, CrsId::Epsg(4326))),
            ),
            _ => (None, None),
        };
        out.push((
            key.clone(),
            Measured {
                native,
                geographic,
                style,
            },
        ));
    }
    out
}

fn bounds(extent: Envelope, crs: CrsId) -> Option<CatalogBounds> {
    let values = [extent.min_x, extent.min_y, extent.max_x, extent.max_y];
    (values.iter().all(|value| value.is_finite())
        && extent.min_x <= extent.max_x
        && extent.min_y <= extent.max_y)
        .then(|| CatalogBounds {
            min_x: extent.min_x.to_string(),
            min_y: extent.min_y.to_string(),
            max_x: extent.max_x.to_string(),
            max_y: extent.max_y.to_string(),
            crs: Some(crs.canonical()),
        })
}

/// The conventional style name of a feature type, from its schema or its first geometry, and
/// whether the schema says every feature is like that.
async fn geometry_style(
    store: &dyn VectorStore,
    context: &QueryContext,
    schema: &tastegeo_datastore_api::FeatureType,
) -> Option<(&'static str, bool)> {
    let column = schema.geometry_attribute.as_ref()?;
    let hint = store
        .schema_type_hints(context, &schema.name)
        .await
        .ok()
        .and_then(|hints| hints.get(column).copied());
    match hint {
        Some(SchemaTypeHint::Point | SchemaTypeHint::MultiPoint) => return Some(("point", true)),
        Some(SchemaTypeHint::Curve | SchemaTypeHint::MultiCurve) => return Some(("line", true)),
        Some(SchemaTypeHint::Surface | SchemaTypeHint::MultiSurface) => {
            return Some(("polygon", true));
        }
        _ => {}
    }
    let first = store
        .query(
            context,
            tastegeo_datastore_api::Query {
                type_name: schema.name.clone(),
                properties: Some(vec![column.clone()]),
                predicate: None,
                bbox: None,
                sort: Vec::new(),
                offset: 0,
                limit: Some(1),
            },
        )
        .await
        .ok()?
        .try_next()
        .await
        .ok()?;
    let name = match first
        .as_ref()
        .and_then(|feature| feature.values.get(column))
    {
        Some(Value::Geometry(Geometry::Point(_) | Geometry::MultiPoint(_))) => "point",
        Some(Value::Geometry(Geometry::LineString(_) | Geometry::MultiLineString(_))) => "line",
        _ => "polygon",
    };
    Some((name, false))
}

/// The catalog's style of that name (the workspace's own first), added when there is none.
/// Features that may be of different kinds get `generic`, which draws each kind its own way.
fn default_style(
    catalog: &mut Catalog,
    resource: &str,
    (name, certain): (&'static str, bool),
) -> String {
    let workspace = resource.split_once(':').map_or("", |(name, _)| name);
    let name = if certain { name } else { "generic" };
    for style in [format!("{workspace}:{name}"), name.to_owned()] {
        if catalog.styles.contains_key(&style) {
            return style;
        }
    }
    catalog.styles.insert(
        name.to_owned(),
        tastegeo_catalog::Style {
            name: name.to_owned(),
            title: None,
            abstract_text: None,
            source: style_source(name),
        },
    );
    name.to_owned()
}

fn style_source(name: &str) -> String {
    let dimension = |value: u8| {
        format!(
            "<ogc:Filter><ogc:PropertyIsEqualTo><ogc:Function name=\"dimension\"><ogc:Function name=\"geometry\"/></ogc:Function><ogc:Literal>{value}</ogc:Literal></ogc:PropertyIsEqualTo></ogc:Filter>"
        )
    };
    let rules = if name == "generic" {
        format!(
            "<Rule>{}{}</Rule><Rule>{}{}</Rule><Rule><ElseFilter/>{}</Rule>",
            dimension(2),
            symbolizer("polygon"),
            dimension(1),
            symbolizer("line"),
            symbolizer("point")
        )
    } else {
        format!("<Rule>{}</Rule>", symbolizer(name))
    };
    format!(
        "<StyledLayerDescriptor version=\"1.0.0\" xmlns=\"http://www.opengis.net/sld\" xmlns:ogc=\"http://www.opengis.net/ogc\"><NamedLayer><Name>{name}</Name><UserStyle><FeatureTypeStyle>{rules}</FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>"
    )
}

fn symbolizer(name: &str) -> &'static str {
    match name {
        "point" => {
            "<PointSymbolizer><Graphic><Mark><WellKnownName>square</WellKnownName><Fill><CssParameter name=\"fill\">#e0453a</CssParameter></Fill></Mark><Size>6</Size></Graphic></PointSymbolizer>"
        }
        "line" => {
            "<LineSymbolizer><Stroke><CssParameter name=\"stroke\">#2563eb</CssParameter></Stroke></LineSymbolizer>"
        }
        "raster" => "<RasterSymbolizer><Opacity>1.0</Opacity></RasterSymbolizer>",
        _ => {
            "<PolygonSymbolizer><Fill><CssParameter name=\"fill\">#aaaaaa</CssParameter></Fill><Stroke><CssParameter name=\"stroke\">#000000</CssParameter></Stroke></PolygonSymbolizer>"
        }
    }
}
