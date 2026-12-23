//! Brings the layer names of a request into the catalog's form, as `GeoServer` accepts them:
//! without the workspace, with spaces around them, or only inside `SLD_BODY`. This runs before
//! authorization, so that the names checked are the names served.

use tastegeo_catalog::Catalog;
use tastegeo_ogc_common::{RequestContext, RequestEncoding, Service};
use tastegeo_wfs::ID_TYPE_NAME;

const NAME_LISTS: [&str; 6] = [
    "LAYERS",
    "QUERY_LAYERS",
    "LAYER",
    "TYPENAMES",
    "TYPENAME",
    "COVERAGE",
];

pub(super) fn normalize(context: &mut RequestContext, catalog: &Catalog) {
    let written = context.encoding == RequestEncoding::Kvp;
    if context.service == Service::Wms {
        take_sld_layers(context);
    }
    if context.service == Service::Wfs
        && context.parameters.values("TYPENAMES") == context.parameters.values("TYPENAME")
    {
        context.parameters = context.parameters.without("TYPENAME");
    }
    // A virtual service adds its own workspace to the names.
    let whole = |name: &str| match &context.workspace {
        Some(_) => name.to_owned(),
        None => qualified(catalog, name),
    };
    let mut parameters = context.parameters.clone();
    // The names of an XML document have namespaces, which are resolved where they are read.
    for key in NAME_LISTS.into_iter().filter(|_| written) {
        if let [value] = parameters.values(key) {
            let mut names = String::with_capacity(value.len());
            for part in value.split_inclusive([',', '(', ')']) {
                let name = part.trim_end_matches([',', '(', ')']);
                names.push_str(&whole(name.trim()));
                names.push_str(&part[name.len()..]);
            }
            if names != *value {
                parameters = parameters.with_value(key, &names);
            }
        }
    }
    // The type of a feature id is a name too: `GetFeatureById` has no other place for it.
    if context.service == Service::Wfs
        && parameters.first("STOREDQUERY_ID").is_some()
        && let [id] = parameters.values("ID")
        && let Some((name, _)) = id.split_once('.')
    {
        let full = match &context.workspace {
            Some(workspace) if !name.contains(':') => format!("{workspace}:{name}"),
            _ => whole(name),
        };
        if full != name {
            parameters = parameters.with_value(ID_TYPE_NAME, &full);
        }
    }
    context.parameters = parameters;
}

/// The layer or layer group with this name in the default workspace, or the only one in any
/// workspace; the name itself otherwise.
fn qualified(catalog: &Catalog, name: &str) -> String {
    if name.is_empty()
        || name.contains(':')
        || catalog.layers.contains_key(name)
        || catalog.layer_groups.contains_key(name)
    {
        return name.to_owned();
    }
    if let Some(workspace) = &catalog.default_workspace {
        let name = format!("{workspace}:{name}");
        if catalog.layers.contains_key(&name) || catalog.layer_groups.contains_key(&name) {
            return name;
        }
    }
    let mut found = catalog
        .layers
        .keys()
        .chain(catalog.layer_groups.keys())
        .filter(|key| key.split_once(':').is_some_and(|(_, local)| local == name));
    match (found.next(), found.next()) {
        (Some(only), None) => only.clone(),
        _ => name.to_owned(),
    }
}

/// A map request with `SLD_BODY` and no `LAYERS` draws the layers the document names.
fn take_sld_layers(context: &mut RequestContext) {
    let parameters = &context.parameters;
    if parameters
        .first("LAYERS")
        .is_some_and(|layers| !layers.trim().is_empty())
    {
        return;
    }
    let Some(layers) = parameters.first("SLD_BODY").and_then(|text| {
        tastegeo_style::request_layers(text, tastegeo_style::ParseLimits::default()).ok()
    }) else {
        return;
    };
    let (mut names, mut styles) = (Vec::new(), Vec::new());
    for layer in &layers {
        if layer.styles.is_empty() {
            names.push(layer.name.as_str());
            styles.push("");
        }
        for style in &layer.styles {
            names.push(layer.name.as_str());
            styles.push(style.name.as_str());
        }
    }
    if !names.is_empty() {
        context.parameters = parameters
            .with_value("LAYERS", &names.join(","))
            .with_value("STYLES", &styles.join(","));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tastegeo_catalog::Layer;

    fn normalized(query: &str) -> RequestContext {
        let mut catalog = Catalog::default();
        for name in ["s:pts", "s:both", "t:both", "bare", "t:bare"] {
            let layer: Layer = serde_json::from_value(serde_json::json!({
                "name": name, "resource": name, "default_style": "point"
            }))
            .unwrap();
            catalog.layers.insert(name.to_owned(), layer);
        }
        let mut context = RequestContext::from_query("names".to_owned(), query.as_bytes()).unwrap();
        normalize(&mut context, &catalog);
        context
    }

    #[test]
    fn finds_the_only_layer_with_a_name_and_leaves_the_rest() {
        let context = normalized(
            "SERVICE=WMS&REQUEST=GetMap&LAYERS=pts,%20s:pts%20,both,bare,none&QUERY_LAYERS=pts",
        );
        assert_eq!(
            context.parameters.first("LAYERS"),
            Some("s:pts,s:pts,both,bare,none")
        );
        assert_eq!(context.parameters.first("QUERY_LAYERS"), Some("s:pts"));

        let context =
            normalized("SERVICE=WFS&REQUEST=GetFeature&TYPENAMES=(pts)(bare)&TYPENAME=(pts)(bare)");
        assert_eq!(context.parameters.first("TYPENAMES"), Some("(s:pts)(bare)"));
        assert_eq!(context.parameters.first("TYPENAME"), None);
        let context = normalized("SERVICE=WFS&REQUEST=GetFeature&STOREDQUERY_ID=x&ID=pts.1.2");
        assert_eq!(context.parameters.first("ID"), Some("pts.1.2"));
        assert_eq!(context.parameters.first(ID_TYPE_NAME), Some("s:pts"));
    }

    #[test]
    fn the_default_workspace_goes_before_the_others() {
        let mut catalog = Catalog {
            default_workspace: Some("t".to_owned()),
            ..Catalog::default()
        };
        let layer: Layer = serde_json::from_value(serde_json::json!({
            "name": "both", "resource": "both", "default_style": "point"
        }))
        .unwrap();
        catalog.layers.insert("s:both".to_owned(), layer.clone());
        catalog.layers.insert("t:both".to_owned(), layer);
        assert_eq!(qualified(&catalog, "both"), "t:both");
    }

    #[test]
    fn the_layers_of_an_sld_become_the_layers_that_are_authorized() {
        let sld = "<StyledLayerDescriptor><NamedLayer><Name>pts</Name><NamedStyle><Name>a</Name></NamedStyle><NamedStyle><Name>b</Name></NamedStyle></NamedLayer><NamedLayer><Name>t:both</Name></NamedLayer></StyledLayerDescriptor>";
        let query = |layers: &str| {
            let mut query = form_urlencoded::Serializer::new(String::new());
            query
                .append_pair("SERVICE", "WMS")
                .append_pair("REQUEST", "GetMap")
                .append_pair("LAYERS", layers)
                .append_pair("SLD_BODY", sld);
            normalized(&query.finish()).parameters
        };
        let all = query("");
        assert_eq!(all.first("LAYERS"), Some("s:pts,s:pts,t:both"));
        assert_eq!(all.first("STYLES"), Some("a,b,"));
        assert_eq!(query("bare").first("LAYERS"), Some("bare"));
    }
}
