//! Who runs this server, as every service document and catalogue record names them.

use std::path::Path;

use crate::{
    Catalog, CatalogError, CatalogImportError, ImportedContactMetadata,
    bounded_optional_service_text, xml_contact_values,
};

impl ImportedContactMetadata {
    /// Every value with its `GeoServer` name and its longest length in bytes.
    fn slots(&mut self) -> [(&'static str, &mut String, usize); 11] {
        [
            ("contactOrganization", &mut self.organization, 1024),
            ("contactPerson", &mut self.person, 1024),
            ("contactPosition", &mut self.position, 1024),
            ("contactVoice", &mut self.voice, 256),
            ("contactFacsimile", &mut self.facsimile, 256),
            ("addressDeliveryPoint", &mut self.delivery_point, 2048),
            ("addressCity", &mut self.city, 1024),
            ("addressState", &mut self.administrative_area, 1024),
            ("addressPostalCode", &mut self.postal_code, 256),
            ("addressCountry", &mut self.country, 1024),
            ("contactEmail", &mut self.email, 1024),
        ]
    }

    /// The values by their `GeoServer` names, empty ones too.
    #[must_use]
    pub fn named(mut self) -> [(&'static str, String); 11] {
        self.slots()
            .map(|(name, value, _)| (name, std::mem::take(value)))
    }

    /// Sets a value by its `GeoServer` name; other names are left alone.
    ///
    /// # Errors
    /// Returns an error for a value that is too long or holds control characters.
    pub fn set(&mut self, name: &str, value: &str) -> Result<(), CatalogError> {
        for (slot, current, limit) in self.slots() {
            if slot == name {
                *current = bounded_optional_service_text(value, limit)
                    .ok_or(CatalogError::InvalidName("contact information"))?;
            }
        }
        Ok(())
    }
}

pub(crate) fn validate(catalog: &Catalog) -> Result<(), CatalogError> {
    let mut contact = catalog.contact.clone().unwrap_or_default();
    for (name, value) in contact.clone().named() {
        contact.set(name, &value)?;
    }
    Ok(())
}

pub(crate) fn import(
    root: &Path,
    analysis: &tastegeo_config::DataDirAnalysis,
    max_bytes: usize,
    catalog: &mut Catalog,
) -> Result<(), CatalogImportError> {
    let Some(entry) = analysis
        .entries
        .iter()
        .find(|entry| entry.relative_path == "global.xml")
    else {
        return Ok(());
    };
    let mut contact = ImportedContactMetadata::default();
    for (name, value) in xml_contact_values(&root.join(&entry.relative_path), max_bytes)? {
        // A value this server does not publish is left out, as an empty one is.
        let _ = contact.set(&name, &value);
    }
    catalog.contact = (contact != ImportedContactMetadata::default()).then_some(contact);
    Ok(())
}
