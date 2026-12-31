use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;

const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NativeConfigDocument {
    schema_version: u32,
    data_dir: Option<PathBuf>,
    tile_cache_dir: Option<PathBuf>,
    state_path: Option<PathBuf>,
    listen_address: Option<String>,
    online_resource: Option<String>,
    watch_data_dir: Option<bool>,
}

#[derive(Clone, Debug, Default)]
struct NativeOverrides {
    data_dir: Option<PathBuf>,
    tile_cache_dir: Option<PathBuf>,
    state_path: Option<PathBuf>,
    listen_address: Option<String>,
    online_resource: Option<String>,
    watch_data_dir: Option<bool>,
}

#[derive(Clone, Debug)]
pub(crate) struct NativeConfigSource {
    document: Option<NativeConfigDocument>,
    overrides: NativeOverrides,
}

#[derive(Clone, Debug)]
pub(crate) struct NativeRuntimeConfig {
    pub(crate) data_dir: PathBuf,
    pub(crate) tile_cache_dir: Option<PathBuf>,
    pub(crate) state_path: Option<OsString>,
    pub(crate) listen_address: Option<String>,
    pub(crate) online_resource: Option<String>,
    pub(crate) watch_data_dir: bool,
}

impl NativeConfigSource {
    pub(crate) fn from_process() -> io::Result<Self> {
        let document = match std::env::var_os("GEOSERVER_RS_CONFIG_FILE") {
            Some(path) => Some(read_document(Path::new(&path))?),
            None => None,
        };
        let overrides = NativeOverrides {
            data_dir: std::env::var_os("GEOSERVER_DATA_DIR").map(PathBuf::from),
            tile_cache_dir: std::env::var_os("GEOSERVER_RS_TILE_CACHE_DIR").map(PathBuf::from),
            state_path: std::env::var_os("GEOSERVER_RS_STATE_PATH").map(PathBuf::from),
            listen_address: optional_unicode_environment("GEOSERVER_RS_LISTEN_ADDRESS")?,
            online_resource: optional_unicode_environment("GEOSERVER_RS_ONLINE_RESOURCE")?,
            watch_data_dir: optional_boolean_environment("GEOSERVER_RS_WATCH_DATA_DIR")?,
        };
        Ok(Self {
            document,
            overrides,
        })
    }

    pub(crate) fn is_configured(&self) -> bool {
        self.document.is_some() || self.overrides.data_dir.is_some()
    }

    pub(crate) fn listener_address(&self) -> Option<&str> {
        self.overrides.listen_address.as_deref().or_else(|| {
            self.document
                .as_ref()
                .and_then(|document| document.listen_address.as_deref())
        })
    }

    pub(crate) fn resolve(self) -> io::Result<NativeRuntimeConfig> {
        resolve_document(self.document, self.overrides)
    }
}

fn optional_unicode_environment(name: &str) -> io::Result<Option<String>> {
    match std::env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(std::env::VarError::NotUnicode(_)) => {
            Err(io::Error::other("invalid native runtime configuration"))
        }
    }
}

fn optional_boolean_environment(name: &str) -> io::Result<Option<bool>> {
    match optional_unicode_environment(name)? {
        Some(value) if value.eq_ignore_ascii_case("true") => Ok(Some(true)),
        Some(value) if value.eq_ignore_ascii_case("false") => Ok(Some(false)),
        Some(_) => Err(io::Error::other("invalid native runtime configuration")),
        None => Ok(None),
    }
}

fn read_document(path: &Path) -> io::Result<NativeConfigDocument> {
    if !path.is_absolute() {
        return Err(io::Error::other("invalid native configuration file"));
    }
    let metadata = std::fs::symlink_metadata(path)
        .map_err(|_| io::Error::other("native configuration file unavailable"))?;
    if !metadata.is_file()
        || metadata.file_type().is_symlink()
        || metadata.len() == 0
        || metadata.len() > MAX_CONFIG_BYTES
    {
        return Err(io::Error::other("invalid native configuration file"));
    }
    let bytes = std::fs::read(path)
        .map_err(|_| io::Error::other("native configuration file unavailable"))?;
    let text = String::from_utf8(bytes)
        .map_err(|_| io::Error::other("invalid native configuration file"))?;
    let document: NativeConfigDocument = serde_json::from_str(&text)
        .map_err(|_| io::Error::other("invalid native configuration file"))?;
    if document.schema_version != 1 {
        return Err(io::Error::other("unsupported native configuration schema"));
    }
    Ok(document)
}

fn resolve_document(
    document: Option<NativeConfigDocument>,
    overrides: NativeOverrides,
) -> io::Result<NativeRuntimeConfig> {
    let document = document.unwrap_or(NativeConfigDocument {
        schema_version: 1,
        data_dir: None,
        tile_cache_dir: None,
        state_path: None,
        listen_address: None,
        online_resource: None,
        watch_data_dir: None,
    });
    let data_dir = overrides
        .data_dir
        .or(document.data_dir)
        .ok_or_else(|| io::Error::other("GEOSERVER_DATA_DIR is required"))?;
    let data_dir = super::validate_native_data_dir(&data_dir)?;
    Ok(NativeRuntimeConfig {
        data_dir,
        tile_cache_dir: overrides.tile_cache_dir.or(document.tile_cache_dir),
        state_path: overrides
            .state_path
            .or(document.state_path)
            .map(PathBuf::into_os_string),
        listen_address: overrides.listen_address.or(document.listen_address),
        online_resource: overrides.online_resource.or(document.online_resource),
        watch_data_dir: overrides
            .watch_data_dir
            .or(document.watch_data_dir)
            .unwrap_or(false),
    })
}

#[cfg(test)]
mod tests {
    use super::{NativeConfigSource, NativeOverrides, read_document, resolve_document};

    fn write_document(path: &std::path::Path, text: &str) {
        std::fs::write(path, text.as_bytes()).unwrap();
    }

    #[test]
    fn bounded_document_resolves_absolute_paths_without_current_directory_fallback() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("data");
        let cache = root.path().join("cache");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(&cache).unwrap();
        let config = root.path().join("native.json");
        let json = serde_json::json!({
            "schema_version": 1,
            "data_dir": data,
            "tile_cache_dir": cache,
            "listen_address": "127.0.0.1:19090",
            "watch_data_dir": false
        });
        write_document(&config, &serde_json::to_string(&json).unwrap());
        let runtime = resolve_document(
            Some(read_document(&config).unwrap()),
            NativeOverrides::default(),
        )
        .unwrap();
        assert_eq!(runtime.data_dir, data.canonicalize().unwrap());
        assert_eq!(runtime.tile_cache_dir, Some(cache));
        assert_eq!(runtime.listen_address.as_deref(), Some("127.0.0.1:19090"));
        assert!(!runtime.watch_data_dir);
    }

    #[test]
    fn explicit_overrides_win_and_probe_address_does_not_require_data_dir() {
        let document = serde_json::from_value(serde_json::json!({
            "schema_version": 1,
            "data_dir": "C:/document-data",
            "listen_address": "127.0.0.1:18081"
        }))
        .unwrap();
        let source = NativeConfigSource {
            document: Some(document),
            overrides: NativeOverrides {
                listen_address: Some("127.0.0.1:28081".to_owned()),
                ..NativeOverrides::default()
            },
        };
        assert_eq!(source.listener_address(), Some("127.0.0.1:28081"));
    }

    #[test]
    fn document_rejects_relative_path_unknown_secret_field_and_invalid_schema() {
        assert!(read_document(std::path::Path::new("relative.json")).is_err());
        let root = tempfile::tempdir().unwrap();
        for value in [
            serde_json::json!({
                "schema_version": 1,
                "data_dir": root.path(),
                "password": "must-not-be-accepted"
            }),
            serde_json::json!({"schema_version": 2, "data_dir": root.path()}),
        ] {
            let path = root.path().join(format!("{}.json", uuid::Uuid::new_v4()));
            write_document(&path, &serde_json::to_string(&value).unwrap());
            assert!(read_document(&path).is_err());
        }
    }
}
