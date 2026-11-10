//! Public route projection preserves the original shared atomic backend and FIDs.
use super::{
    FeatureStream, FeatureType, JoinQuery, Query, QueryContext, RoutedVectorStore, StoreError,
    VectorRoute, VectorStore,
};
use futures_util::StreamExt;
use std::collections::BTreeMap;

impl VectorRoute {
    pub(super) fn public_schema(&self, mut schema: FeatureType) -> FeatureType {
        if self.hide_identifiers {
            let keys = self.store.identifier_attributes(&self.native_type);
            schema
                .attributes
                .retain(|attribute| !keys.contains(&attribute.name));
        }
        schema
    }

    pub(super) async fn prepare_query(
        &self,
        context: &QueryContext,
        query: &mut Query,
    ) -> Result<(), StoreError> {
        if self.hide_identifiers {
            let mut schema =
                self.public_schema(self.store.schema(context, &self.native_type).await?);
            schema.name.clone_from(&query.type_name);
            prepare_query(&schema, query)?;
        }
        Ok(())
    }
}

pub(super) fn prepare_query(schema: &FeatureType, query: &mut Query) -> Result<(), StoreError> {
    query.validate(schema)?;
    if query.properties.is_none() {
        query.properties = Some(
            schema
                .attributes
                .iter()
                .map(|attribute| attribute.name.clone())
                .collect(),
        );
    }
    Ok(())
}

pub(super) fn project_stream(
    stream: FeatureStream,
    properties: Option<Vec<String>>,
) -> FeatureStream {
    let Some(properties) = properties else {
        return stream;
    };
    Box::pin(stream.map(move |result| {
        let mut feature = result?;
        feature.values.retain(|name, _| properties.contains(name));
        Ok(feature)
    }))
}

impl RoutedVectorStore {
    /// Selects public key attribute visibility without changing native identity or
    /// splitting a shared transaction backend. Existing routes remain exposed.
    ///
    /// # Errors
    /// Returns `TypeNotFound` when the public route does not exist.
    pub fn set_primary_keys_exposed(
        &mut self,
        public_type: &str,
        exposed: bool,
    ) -> Result<(), StoreError> {
        self.routes
            .get_mut(public_type)
            .ok_or(StoreError::TypeNotFound)?
            .hide_identifiers = !exposed;
        Ok(())
    }

    pub(super) async fn visibility_schemas(
        context: &QueryContext,
        routes: &[(&String, &VectorRoute)],
    ) -> Result<BTreeMap<String, FeatureType>, StoreError> {
        let mut schemas = BTreeMap::new();
        for (name, route) in routes {
            if route.hide_identifiers {
                let mut schema =
                    route.public_schema(route.store.schema(context, &route.native_type).await?);
                schema.name.clone_from(name);
                schemas.insert((*name).clone(), schema);
            }
        }
        Ok(schemas)
    }

    pub(super) async fn prepare_visible_join(
        &self,
        context: &QueryContext,
        query: &mut JoinQuery,
    ) -> Result<BTreeMap<String, Vec<String>>, StoreError> {
        if !query.sources.iter().any(|source| {
            self.routes
                .get(&source.type_name)
                .is_some_and(|route| route.hide_identifiers)
        }) {
            return Ok(BTreeMap::new());
        }
        let mut schemas = Vec::new();
        for source in &query.sources {
            schemas.push(self.schema(context, &source.type_name).await?);
        }
        query.validate(&schemas)?;
        let mut projections = BTreeMap::new();
        for (source, schema) in query.sources.iter_mut().zip(schemas) {
            if self
                .routes
                .get(&source.type_name)
                .is_some_and(|route| route.hide_identifiers)
            {
                let properties = source.properties.get_or_insert_with(|| {
                    schema
                        .attributes
                        .iter()
                        .map(|attribute| attribute.name.clone())
                        .collect()
                });
                projections.insert(source.alias.clone(), properties.clone());
            }
        }
        Ok(projections)
    }
}
